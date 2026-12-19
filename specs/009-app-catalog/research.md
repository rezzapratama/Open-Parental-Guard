> Catatan historis: path di dokumen ini adalah keadaan sebelum pemindahan. Peta lama → baru: specs/PATH-HISTORY.md.

# Research: Katalog Aplikasi dan Blokir per Kategori

Tanggal: 2026-12-16. Keputusan didasarkan pada kode di cabang ini dan sumber publik yang disebut.

## Konteks

Orang tua ingin memblokir "TikTok", bukan dua puluh domain. OAF memakai `app_id` dan kelas aplikasi. Pagari belum punya lapisan ini.

## Bukti dari kode pagari

- `opg-core/src/webfilter/domain.rs:10-36`: `normalize_domain` menurunkan URL menjadi host, menolak IP literal dan karakter non-ASCII, dan membatasi panjang DNS.
- `opg-core/src/policy/matcher.rs:38-50`: `match_blocked_domain` memindai daftar linear. Setiap entri dialokasikan ulang.
- `opg-core/src/policy/mod.rs:70-73`: `PolicyEngine::check_domain` mengkloning seluruh daftar blokir untuk setiap kueri DNS.
- `opg-core/src/policy/parse.rs:7-16`: payload `/rules` punya delapan kunci. `desktop-dashboard/src-tauri/src/sync.rs:1363-1403` membentuk payload yang sama.
- `android-agent/app/src/main/java/org/openparentalguard/agent/service/WebFilterService.kt:142-144`: DNS question direkam lalu dicocokkan lewat `PolicyEngine::check_domain`.
- `android-agent/app/src/main/java/org/openparentalguard/agent/service/AppMonitorAccessibilityService.kt:223`: daftar blokir yang sama dipakai untuk URL browser.

## Bukti dari OAF

- `open-app-filter/src/fwx_custom_feature.c`: `app_id` = `class_id * 1000 + suffix`. Maks 16 fitur per app. Domain, URI, protokol, port, dan payload.
- `oaf/src/fwx.h`: pola fitur dicocokkan dengan AC automaton dan regex DNS.
- `open-app-filter/files/feature.bin`: basis data utama terenkripsi dan diperbarui online.

## Keputusan

1. **Katalog dipakai di dashboard, bukan dikirim ke agen.** Dashboard memperluas pilihan app dan kategori menjadi `blocked_domains` saat menyajikan `/rules`. Alasan: wire agen tidak berubah, batas kepercayaan tetap satu daftar, dan fitur bisa rilis tanpa update Android. Konsekuensi: atribusi app pada riwayat dilakukan di dashboard.
2. **ID aplikasi berupa string stabil** (`tiktok`), bukan angka. Angka OAF membawa makna kelas. String lebih mudah dibaca, diimpor, dan diuji.
3. **Kategori adalah enum tertutup** untuk 009: `social`, `video`, `games`, `messaging`, `education`, `other`. Enum mencegah kategori bebas yang tidak punya arti di UI.
4. **Pencocokan domain paling spesifik menang.** Subdomain mengikuti domain induk. Seri diselesaikan dengan ID aplikasi leksikografis agar deterministik.
5. **Matcher efisien masuk 009.** `DomainMatcher` memeriksa host dan setiap sufiks label. Ini prasyarat untuk 010. `check_domain` tetap ada sebagai API kompatibel.
6. **Katalog bawaan kecil dan tertanam.** File JSON di `opg-core` lewat `include_str!`. Tambahan pengguna disimpan dashboard. Tanpa server.
7. **Tidak menyalin data atau kode OAF.** OAF GPL-2.0. Pagari MPL-2.0. Domain kurasi ditulis sendiri.

## Alternatif yang ditolak

- Kirim katalog penuh ke agen: menambah payload dan parser Kotlin tanpa kebutuhan 009.
- Pakai `app_id` numerik OAF: mengikat ke skema GPL dan sulit dibaca.
- DPI SNI/QUIC: di luar cakupan. Dicatat di 010 atau spec berikutnya.
- Unduh katalog dari server: melanggar prinsip tanpa server developer.

## Risiko

- Domain CDN dipakai beberapa aplikasi. Mitigasi: domain paling spesifik menang, tampilkan app yang cocok di riwayat, izinkan aplikasi kustom.
- Katalog bawaan bisa basi. Mitigasi: impor dan ekspor JSON, versi katalog.
- `normalize_domain` menolak IDN non-ASCII. Mitigasi: pengguna memasukkan bentuk punycode (`xn--`). Dicatat di dokumen.

## Hasil pengukuran (2026-12-16)

Lingkungan: macOS, mesin pengembang, Rust `--release` untuk lookup dan build debug untuk ukuran JSON.

- 10.000 lookup katalog (200 aplikasi, 20 domain per aplikasi): **2,09 ms**, semua 10.000 cocok. Target SC-005: di bawah 200 ms. Lulus dengan margin besar.
- Ukuran JSON `/rules` dengan seluruh aplikasi bawaan terpilih: **1.067 byte**.
- Batas 2 MiB katalog dan 500 aplikasi belum diuji dengan data maksimum. Uji batas ada di unit test, bukan benchmark memori.
