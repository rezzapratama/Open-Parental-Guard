> Catatan historis: path di dokumen ini adalah keadaan sebelum pemindahan. Peta lama → baru: specs/PATH-HISTORY.md.

# Research: Mesin Kebijakan M2 dan Penegakan Android

Semua keputusan teknis di bawah menyelesaikan pertanyaan desain untuk spec 002. Tidak ada `NEEDS CLARIFICATION` yang tersisa.

## R1. Tempat mesin kebijakan bersama

**Decision**: Buat modul `opg-core::policy` dengan submodul `model`, `parse`, `matcher`, dan `decision`. Mesin berupa fungsi murni ditambah objek stateful `PolicyEngine`. Mesin tidak membaca jam, zona waktu, penyimpanan, atau sensor. Pemanggil memberi `local_minute`, `weekday`, `used_ms_today`, dan `monotonic_ms`.

**Rationale**: `opg-core` sudah menjadi crate bersama. Android memakainya lewat UniFFI, desktop memakainya sebagai crate langsung. Satu implementasi memenuhi FR-001 sampai FR-007. Masukan waktu dari pemanggil menjaga mesin deterministik dan mengikuti SC-002.

**Alternatives considered**: Crate baru `opg-policy`; menambah crate dan pipeline build tanpa manfaat. Logika di Kotlin lalu disalin ke Rust; melanggar satu sumber keputusan.

## R2. Model UniFFI dan binding Android

**Decision**: Ekspor record, enum, error, dan satu objek `PolicyEngine` dari `opg-core/src/lib.rs`. Tipe Rust yang sama memakai derive `uniffi` dan `serde`. Binding Kotlin dihasilkan ulang ke `android-agent/app/src/main/java/uniffi/opg_core/opg_core.kt` dengan `uniffi-bindgen`. Tiga `.so` per-ABI dibangun ulang secara manual lalu dikomit. Perintah ada di `opg-core/README.md`.

**Rationale**: Pola ini sudah dipakai pairing. Satu objek memegang snapshot aturan dan latch jam di memori Rust. Mutex internal membuat baca dan ganti aturan aman antar-thread layanan Android.

**Alternatives considered**: JSON string untuk setiap panggilan; menambah parsing di setiap keputusan dan memperlambat SC-002. Beberapa objek global terpisah; menyulitkan penggantian snapshot atomik.

## R3. Parsing dan validasi ketat

**Decision**: `parse_rules_json(json)` memeriksa tiga hal sebelum deserialisasi ke `FamilyRules`.

1. Teks harus JSON valid dan akar harus objek.
2. Objek harus memuat sedikitnya satu dari delapan kunci yang dikenal: `blocked_packages`, `time_limits`, `blocked_domains`, `keywords`, `call_rules`, `capabilities`, `downtime`, `always_allowed`.
3. Semua field yang ada harus bertipe benar. Angka negatif, pecahan, atau di luar rentang ditolak. Field yang hilang memakai nilai bawaan kosong agar payload dashboard lama tetap terbaca.

Kunci asing di tingkat atas diabaikan agar penambahan field di masa depan tidak merusak agen baru. Nilai `days` yang tidak dikenal, `start_minute` atau `end_minute` di luar `0..=1439`, `start_minute == end_minute`, dan tipe salah di dalam jadwal menolak seluruh payload. `unpairedByParent` tidak lagi memanggil parse `{}`; ia memanggil `clear()`.

**Rationale**: Memenuhi FR-011 dan edge case "aturan dengan nilai negatif atau tipe salah ditolak seluruhnya". Parser `org.json` lama memakai `optJSON*` yang diam-diam mengubah tipe salah menjadi nilai kosong. Pemeriksaan "sedikitnya satu kunci dikenal" mencegah payload asing menghapus aturan baik.

**Alternatives considered**: `deny_unknown_fields`; menolak field aditif dari dashboard versi berikutnya sehingga bertentangan dengan asumsi perluasan format. Validasi hanya di Kotlin; melanggar satu sumber dan tidak melindungi desktop.

## R4. Snapshot atomik dan muat ulang tanpa restart

**Decision**: `PolicyEngine` menyimpan `FamilyRules` di dalam `Mutex`. `replace_rules_json` memvalidasi dulu, baru menukar aturan. Jika gagal, aturan lama tetap utuh. Android menyimpan `PolicyEngine` di `RulesStore` sebagai satu-satunya sumber aturan. `SyncClient.applyRules` memanggil `replace_rules_json`; cache SharedPreferences ditulis hanya setelah berhasil. Semua pemanggil (`AppMonitorAccessibilityService`, `CallGuardService`, `DeviceOwnerTier`, `SmsKeywordScanner`) membaca mesin pada keputusan berikutnya.

Aturan kata kunci tetap disaring kapabilitas di sisi Android: jika `capabilities.keywords` mati, daftar kata kunci efektif kosong. Aturan mentah di mesin tidak diubah.

**Rationale**: Memenuhi FR-010, FR-012, SC-003, SC-004. Penggantian objek tidak perlu restart. Cache lama tanpa field baru tetap dimuat dengan nilai bawaan.

**Alternatives considered**: Menyimpan beberapa field `@Volatile` di Kotlin lalu menyusun ulang mesin; membuka celah snapshot setengah jadi.

## R5. Jam mundur dan perubahan zona waktu

**Decision**: `PolicyEngine` menyimpan latch downtime `until_elapsed_ms`. Saat downtime menjadi aktif untuk aplikasi yang tidak selalu-diizinkan, mesin menghitung sisa menit sampai jendela downtime berakhir. Nilai itu disimpan sebagai `monotonic_ms + sisa`. Selama latch aktif dan `monotonic_ms < until_elapsed_ms`, keputusan downtime tetap blokir walaupun jam lokal atau hari dari pemanggil sekarang di luar jadwal. Latch hilang setelah waktu monotonik melewati batas, atau setelah aturan baru berhasil diganti.

**Rationale**: Memenuhi edge case "perubahan zona waktu atau jam mundur tidak boleh membuka blokir yang sedang aktif". Waktu monotonik (`SystemClock.elapsedRealtime`) tidak terpengaruh jam dinding atau zona waktu. Latch di memori tidak butuh penyimpanan; SC-002 tetap terpenuhi.

**Batasan**: Latch hilang saat proses mati atau perangkat reboot. Setelah itu mesin menilai ulang dengan jam saat itu. Ini dicatat sebagai `shortcut` di kode. Tingkatkan dengan menyimpan nomor boot dan batas waktu jika restart harus mempertahankan latch.

**Alternatives considered**: Menyimpan waktu dinding akhir jendela; justru bisa dilompati dengan memajukan jam. Menyimpan latch di SharedPreferences; `elapsedRealtime` tidak valid lintas reboot dan menambah I/O di luar mesin.

## R6. Semantik jadwal downtime

**Decision**: Satu jadwal berisi `active`, `days`, `start_minute`, dan `end_minute`. Hari adalah hari mulai. Jendela berlaku pada `[start, end)`.

- Jika `start < end`: berlaku saat hari ini ada di `days` dan `start <= menit < end`.
- Jika `start > end`: berlaku saat hari ini ada di `days` dan `menit >= start`, atau kemarin ada di `days` dan `menit < end`.
- `active = false`, `days` kosong, atau `start == end` tidak pernah berlaku; `start == end` ditolak saat validasi.
- Dua jadwal yang beririsan dihitung satu blokir.

`end` tepat pada menit selesai tidak berlaku. `always_allowed` hanya mengecualikan downtime.

**Rationale**: Memenuhi US2 dan FR-006 sampai FR-008. Jendela setengah terbuka membuat 06.30 tepat sudah diizinkan.

**Alternatives considered**: Hari kalender untuk porsi setelah tengah malam; membuat jadwal Sabtu 21.00-06.30 tidak berlaku pada Minggu dini hari.

## R7. Paritas pencocok lama

**Decision**: Port langsung dari Kotlin ke Rust dengan tes yang memindahkan semua kasus `CallPolicyTest`, `ProtocolTest`, `KeywordTest`, dan `EnforcementTest` yang relevan.

- **Domain**: urutan yang sama: trim, lowercase, buang skema `://`, potong sebelum `/`, `?`, `#`, potong sebelum spasi, ambil setelah `@` terakhir, potong sebelum `:`, buang awalan `www.`. Domain terblokir di-trim, lowercase, buang awalan `www.`. Cocok jika host sama atau berakhiran `.domain`.
- **Panggilan**: ambil digit, pakai 9 digit terakhir jika kedua nomor minimal 9 digit dan hasilnya minimal 6 digit; jika kurang dari 6 digit, cocok persis. Blokir menang atas izin. Mode hanya-izin menolak nomor tersembunyi dan nomor yang tidak ada di daftar izin. Nomor tanpa digit ditolak hanya pada mode hanya-izin.
- **Panggilan, digit non-ASCII**: nomor telepon Android praktis berupa digit ASCII. Implementasi Rust memakai `is_ascii_digit`; digit desimal non-ASCII merupakan selisih tepi yang tidak muncul di kasus uji lama. Catat di kontrak bila kelak perlu paritas penuh.
- **Kata kunci**: normalisasi NFD, buang tanda kombinasi, lowercase, gabung semua spasi/Unicode separator menjadi satu spasi, trim. Cocokkan seluruh kata kecuali karakter awal atau akhir kata kunci berasal dari aksara tanpa spasi: Han, Hiragana, Katakana, Thai, Lao, Khmer, Myanmar. Kata kunci kosong atau hanya tanda baca tidak pernah cocok. Kembalikan kata kunci seperti tulisan orang tua.
- **Batas waktu**: blokir jika `used_ms >= limit_menit * 60_000`. Batas 0 menit langsung memblokir. Perkalian memakai `saturating_mul`.

**Rationale**: Memenuhi FR-003, FR-004, FR-005, FR-015, dan SC-001. Dependensi `unicode-normalization` dan `unicode-script` memberi normalisasi dan properti aksara yang sama.

**Alternatives considered**: Regex ala Kotlin di Rust; `regex` tidak mendukung look-around properti aksara tanpa dependensi tambahan. Tabel aksara manual; rawan selisih.

## R8. Urutan keputusan aplikasi dan penangguhan

**Decision**: `decide_app` memakai urutan:

1. Paket ada di `blocked_packages` menghasilkan `close` dengan alasan `blocked_package`.
2. Paket punya batas waktu dan `used_ms >= batas` menghasilkan `close` dengan alasan `time_limit_exceeded`.
3. Downtime aktif (termasuk latch), paket tidak ada di `always_allowed`, dan tidak terkena aturan 1 atau 2 menghasilkan `close` dengan alasan `downtime`.
4. Selain itu `allow` dengan alasan `allowed`.

Aturan Device Owner "tangguhkan semua aplikasi berbatas waktu saat Accessibility mati" tetap lapisan tipis Android. Lapisan ini memakai `decide_app` untuk paket yang bisa dihitung dan menambah paket berbatas waktu saat tidak bisa dihitung. Alasan: perilaku itu khusus tingkat OS Android dan bukan kebijakan keluarga untuk platform lain.

**Rationale**: Memenuhi FR-002, FR-007, FR-008. Aplikasi selalu-diizinkan tetap kena blokir eksplisit dan batas waktu.

**Alternatives considered**: Memasukkan fallback Device Owner ke mesin bersama; membocorkan detail OS ke semua platform.

## R9. Pelaporan kegagalan penegakan

**Decision**: Tambah field aditif `enforcement_failures: Vec<EnforcementFailure>` pada `/status` dan `DeviceStatus`. Bentuk satu entri: `{ "code": string, "package": string }`; `package` kosong untuk kegagalan tingkat perangkat. Kode awal: `accessibility_off`, `suspend_refused`, `suspend_error`, `home_failed`, `rules_rejected`, `usage_unavailable`. Daftar diduplikasi dan dibatasi 50 entri per push.

`SyncClient` diubah agar kegagalan validasi `/rules` tidak melewati `pushStatus`. Payload ditolak dicatat sebagai `rules_rejected`, aturan baik terakhir tetap dipakai, lalu status tetap dikirim. Kegagalan jaringan tetap membuat push dilewati karena dashboard memang tidak terjangkau. `DeviceOwnerTier.enforce` mengembalikan paket yang ditolak atau gagal ditangguhkan. `AppMonitorAccessibilityService` mencatat `home_failed` saat aksi pulang gagal. Status kegagalan bersifat live-only seperti `paused_packages`.

Dashboard menampilkan daftar kegagalan di `describeStatus`. Kegagalan tidak memblokir perangkat dan tidak mengubah keputusan izin.

**Rationale**: Memenuhi FR-014 dan US4. `accessibility_on = false` yang sudah ada tetap dipertahankan; kode `accessibility_off` membuat kegagalan terlihat dalam satu daftar. `rules_rejected` menjelaskan kenapa aturan baru belum berlaku.

**Alternatives considered**: Field persisten per perangkat; kegagalan basi setelah pulih. Hanya memakai alert yang ada; kegagalan suspend dan home tidak terlihat.

## R10. Penyimpanan dan perintah dashboard

**Decision**: Simpan downtime di `downtime.json` dan always-allowed di `always-allowed.json`, mengikuti pola satu file per kategori. Tambah perintah Tauri `get_downtime`, `set_downtime`, `get_always_allowed`, `set_always_allowed`. `set_*` memvalidasi lewat tipe dan fungsi `opg_core::policy` sebelum `save_then_keep`. `RulesResponse` menambah `downtime` dan `always_allowed` di belakang enam field lama. UI dashboard menambah panel untuk mengubah jam, hari, status aktif, dan daftar selalu-diizinkan.

**Rationale**: Memenuhi FR-013. `rules.json` tetap array string polos. Urutan enam field lama tidak berubah; tes JSON eksak yang ada diperbarui untuk dua field baru di belakang.

**Alternatives considered**: Menggabung semua aturan ke `rules.json`; memigrasi data lama tanpa perlu dan melanggar bentuk file yang sudah dikunci tes.

## R11. Dependensi, lockfile, dan `.so`

**Decision**: Tambah `serde`, `serde_json`, `unicode-normalization`, dan `unicode-script` ke `opg-core/Cargo.toml`. Perbarui lockfile terkait. Setelah implementasi, jalankan ulang `uniffi-bindgen`, bangun tiga `.so` per-ABI, lalu komit. Periksa advisory dependensi baru sebelum menutup tugas.

**Rationale**: Diperlukan untuk parsing, normalisasi, dan binding. `.so` lama tidak mengekspor simbol mesin kebijakan sehingga instrumented test dan runtime akan gagal tanpa build ulang.

**Batasan**: Otomasi `cargo-ndk` belum ada; `.so` tetap dikomit manual seperti keputusan sebelumnya.

**Alternatives considered**: Menunda build `.so`; aplikasi Android akan gagal memuat simbol baru.

## R12. Uji dan gerbang verifikasi

**Decision**: Uji Rust menjadi bukti utama perilaku mesin: paritas aturan lama, batas downtime di semua kombinasi hari dan menit tepi, latch jam dan zona waktu, parsing ketat, dan presedensi. Uji desktop mengunci JSON `/rules` baru dan perilaku status. Uji JVM Android menguji adaptor tipis, penyimpanan cache, dan pemanggilan mesin. Uji manual emulator mencakup satu siklus sync, penolakan payload rusak, dan kegagalan penegakan.

**Rationale**: Sesuai gerbang CI yang ada (`core-ci.yml`). Scout 002 tidak menambah alat uji baru.
