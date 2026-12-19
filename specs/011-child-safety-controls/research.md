> Catatan historis: path di dokumen ini adalah keadaan sebelum pemindahan. Peta lama → baru: specs/PATH-HISTORY.md.

# Research: Kontrol Keamanan Anak

## 1. Penegakan Filter di Android

**Decision**: Pakai tiga lapis: `VpnService` untuk filter DNS seluruh perangkat, `AccessibilityService` untuk halaman blokir dan deteksi browser, dan `DevicePolicyManager` sebagai Device Owner untuk always-on VPN, kontrol Private DNS, dan perlindungan uninstall.

**Rationale**: `VpnService` menangkap semua aplikasi tanpa root. `AccessibilityService` menangani browser tertanam dan URL yang tidak lewat DNS lokal. Device Owner menutup bypass konfigurasi yang tidak bisa dikunci aplikasi biasa.

**Alternatives considered**: (a) Hanya `AccessibilityService`: mudah dilewati aplikasi lain dan tidak menangkap semua trafik. (b) Hanya `VpnService`: DoH, Private DNS, dan IP literal lolos. (c) Root: melanggar batas produk dan tidak portabel.

## 2. Strategi Daftar Filter Porno dan Iklan

**Decision**: Simpan kategori sebagai metadata di `opg-core::webfilter`. Bawaan proyek berisi daftar kecil yang dimiliki proyek. Daftar pihak ketiga diimpor pengguna lewat mekanisme 010. Urutan evaluasi: allowlist orang tua, blokir eksplisit, kategori porno, kategori iklan, default izin. Tanpa TLS interception.

**Rationale**: Repo publik tidak boleh membundel daftar berlisensi ketat atau berukuran besar. Evaluasi berlapis memberi kontrol orang tua dan hasil yang dapat diuji. DNS-level ad blocking bersifat best-effort dan tidak merusak sertifikat.

**Alternatives considered**: (a) Bundel EasyList/daftar besar: masalah lisensi dan ukuran repo. (b) MITM TLS: merusak keamanan, butuh sertifikat root, dan tidak sesuai Prinsip IV. (c) Tanpa allowlist: banyak aplikasi penting rusak.

## 3. Deteksi Bypass

**Decision**: Deteksi perubahan konfigurasi VPN, Private DNS, proxy, browser baru, mode pesawat, dan pencabutan izin. Kirim alert ke orang tua. Bila Device Owner tersedia, kunci always-on VPN dan larang konfigurasi VPN pengguna. Bila tidak, tampilkan status "best-effort" yang jujur.

**Rationale**: Tidak semua bypass bisa dicegah tanpa root atau Device Owner. Mendeteksi dan melaporkan lebih jujur daripada mengklaim perlindungan penuh.

**Alternatives considered**: (a) Klaim perlindungan penuh: menyesatkan. (b) Blokir semua aplikasi baru: merusak pengalaman. (c) Root: di luar batas.

## 4. Provisioning Device Owner

**Decision**: Dukung dua jalur: provisioning saat setup awal perangkat (QR atau NFC) dan `adb shell dpm set-device-owner` untuk pengujian. Tanpa Device Owner, fitur tamper dan always-on VPN berjalan best-effort dengan peringatan.

**Rationale**: Device Owner memberi kontrol yang dibutuhkan spec. Jalur adb mempercepat pengujian tanpa mengorbankan keamanan rilis.

**Alternatives considered**: (a) Wajib Device Owner: menghalangi pengguna yang tidak mau reset perangkat. (b) Tanpa Device Owner: spec tamper tidak bisa dipenuhi penuh.

## 5. Transport Remote

**Decision**: LAN memakai mDNS dan transport `opg-net` yang ada. Remote memakai `remote/tsnetshim` (tsnet in-process) di jaringan milik pengguna. Tidak ada relay pengembang. Pairing dan kunci yang ada dipakai untuk autentikasi sesi.

**Rationale**: Memenuhi Prinsip II dan mendukung remote wajib. tsnet sudah ada di repo dan tidak menambah server.

**Alternatives considered**: (a) Relay cloud pengembang: melanggar konstitusi. (b) Port forwarding manual: tidak aman dan sulit bagi pengguna. (c) LAN saja: ditolak saat klarifikasi.

## 6. Autentikasi dan Pemulihan Orang Tua

**Decision**: Kredensial disimpan sebagai hash Argon2id. Kode pemulihan 128-bit dibuat sekali, ditampilkan sekali, lalu disimpan sebagai hash. Perangkat orang tua kedua dapat dipasangkan untuk memulihkan akses. Tidak ada kredensial di kode atau log.

**Rationale**: Argon2id dan kode sekali pakai memberi keamanan tanpa server. Dua jalur pemulihan menghindari kehilangan data.

**Alternatives considered**: (a) PIN polos: lemah. (b) Pemulihan lewat email/cloud: melanggar local-first. (c) Tanpa pemulihan: memaksa reset.

## 7. Mode Senyap

**Decision**: Mode senyap memerlukan consent wali yang dicatat dan dapat dicabut. Ia hanya menyembunyikan indikator aplikasi. Indikator OS (kamera, mikrofon, lokasi, sesi layar) tidak disentuh. Setiap akses masuk audit log.

**Rationale**: Menghormati permintaan wali tanpa melanggar batas sistem operasi. Audit memberi akuntabilitas.

**Alternatives considered**: (a) Selalu terlihat: ditolak pengguna. (b) Sembunyikan indikator OS: tidak mungkin secara sah dan berisiko. (c) Tanpa consent: tidak dapat diaudit.

## 8. Metadata Komunikasi dan Isi Pesan

**Decision**: Metadata notifikasi dari `NotificationListenerService` yang ada. Metadata panggilan dan SMS dari izin Android yang ada. Isi pesan disumbunyikan secara bawaan. Isi hanya ditampilkan setelah kredensial orang tua dan consent tercatat. Semua data dienkripsi di storage lokal.

**Rationale**: Memenuhi paritas penuh dengan kontrol privasi. Data tetap di perangkat.

**Alternatives considered**: (a) Semua isi terbuka: risiko privasi besar. (b) Tanpa metadata: tidak memenuhi spec. (c) Simpan di cloud: melanggar konstitusi.

## 9. Sesi Kamera, Mikrofon, dan Layar

**Decision**: Layar memakai `MediaProjection`, kamera memakai CameraX/Camera2, mikrofon memakai `AudioRecord`. Setiap sesi memakai foreground service dengan tipe yang benar, kredensial orang tua, batas 15 menit, dan audit log. Streaming lewat `opg-net`, terenkripsi. Tidak ada rekaman bawaan.

**Rationale**: API ini resmi dan menampilkan indikator OS. Batas waktu dan audit mengurangi penyalahgunaan.

**Alternatives considered**: (a) Akses diam-diam: tidak mungkin dan melanggar prinsip. (b) Rekaman penuh: penyimpanan dan privasi berlebihan. (c) Server relay: melanggar konstitusi.

## 10. Penyimpanan, Retensi, dan Audit

**Decision**: Perluas `opg-core::storage` dengan record untuk blocked event, communication metadata, remote session, consent, dan audit log. Retensi 30 hari. Ekspor dan hapus memakai modul yang ada. Audit log bersifat append-only.

**Rationale**: Menggunakan ulang storage terenkripsi dan retensi yang sudah diuji. Tidak perlu database baru.

**Alternatives considered**: (a) File JSON terpisah: sulit dijaga konsistensi dan enkripsi. (b) Database baru: duplikasi. (c) Tanpa audit: tidak memenuhi spec.

## 11. Uji dan Verifikasi

**Decision**: Test-first untuk aturan inti Rust. Uji instrumented untuk VpnService, accessibility, Device Owner, MediaProjection, dan izin. Uji dua perangkat untuk pairing, filter, tamper, remote, geofence, dan SOS. Uji baterai dan tangkapan jaringan untuk bukti tidak ada URL keluar.

**Rationale**: Banyak perilaku bergantung pada OS dan perangkat nyata. Unit test saja tidak cukup.

**Alternatives considered**: (a) Hanya unit test: tidak membuktikan penegakan OS. (b) Hanya manual: tidak regresi-safe.

## 12. Kinerja dan Baterai

**Decision**: Ukur keputusan filter dengan benchmark Rust, pemakaian baterai dengan Battery Historian pada perangkat referensi, latensi remote dengan uji dua perangkat, dan kepatuhan data usage dengan kuota penghitung OS. Target mengikuti SC-001 sampai SC-021.

**Rationale**: Target spec dapat diukur dan dibandingkan antar perubahan.

**Alternatives considered**: (a) Tanpa benchmark: regresi tidak terlihat. (b) Klaim vendor: tidak dapat diaudit.

## 13. Pilihan Kamera Remote

**Decision**: Tambahkan field `camera_facing` bertipe enum `front` atau `back` pada `session.request`. `opg-core::session` memvalidasi nilai dan durasi. `android-agent` memilih lensa dengan CameraX/Camera2. Indikator kamera sistem operasi tetap tampil. Nilai tidak valid ditolak dengan `invalid_payload`.

**Rationale**: Pilihan kamera adalah kebutuhan paritas. Validasi di inti menjaga kontrak tetap deterministik antarplatform.

**Alternatives considered**: (a) Hanya kamera belakang: tidak memenuhi FR-054. (b) Pilihan di UI tanpa validasi inti: kontrak menjadi longgar. (c) Beberapa kamera sekaligus: menambah beban baterai dan tidak diminta.

## 14. Laporan Penggunaan Data per Aplikasi

**Decision**: Baca pemakaian data dengan `NetworkStatsManager` untuk seluler dan Wi-Fi per `package_id`, dan rekonsiliasi dengan penghitung OS. `opg-core::storage` menyimpan `DataUsageRecord` berisi byte masuk dan keluar per periode. Selisih terhadap penghitung OS harus maksimal 5%. Jangan simpan URL atau isi. Pembacaan memerlukan izin `PACKAGE_USAGE_STATS`.

**Rationale**: `NetworkStatsManager` memberi data per aplikasi tanpa root. Rekonsiliasi memenuhi SC-016.

**Alternatives considered**: (a) `TrafficStats` saja: hanya total sejak boot dan tidak per periode. (b) VPN counter saja: tidak memisahkan Wi-Fi dan seluler dengan akurat. (c) Server pengembang: melanggar Prinsip II.

## 15. Lokasi Real-Time

**Decision**: Pakai ulang `opg-core::location` dan `LocationTracker`. Saat izin lokasi aktif, kirim posisi terbaru dengan latensi maksimal 60 detik lewat `opg-net`. Indikator lokasi sistem operasi tetap terlihat. Pengambilan berhenti saat izin dicabut.

**Rationale**: Memakai ulang tracker yang ada mengurangi kode baru. Batas 60 detik memenuhi SC-017 sambil menjaga anggaran baterai.

**Alternatives considered**: (a) Interval 1 detik: melanggar SC-007. (b) Tanpa batas waktu data: orang tua melihat posisi basi. (c) Lokasi latar tanpa indikator: melanggar FR-056.

## 16. Riwayat Perjalanan 30 Hari

**Decision**: Simpan titik lokasi terpilih sebagai `LocationHistory` di storage terenkripsi dengan retensi 30 hari. Dashboard menampilkan rangkaian titik dan menyediakan hapus riwayat. Data dihapus oleh `storage::retention` dan `storage::export`.

**Rationale**: Retensi sama dengan data lain. Hapus eksplisit memenuhi SC-018.

**Alternatives considered**: (a) Simpan semua titik mentah: boros dan menambah risiko privasi. (b) Riwayat di cloud: melanggar Prinsip II dan III. (c) Tanpa hapus: tidak memenuhi FR-057.

## 17. Deteksi Kata Kunci Media Sosial dan Chat

**Decision**: Perluas `KeywordAlerts` dan `SmsKeywordScanner` untuk mencocokkan daftar kata kunci lokal pada teks yang terlihat di media sosial dan chat. Hanya event kecocokan yang disimpan: kata kunci, aplikasi, waktu, dan jenis. Isi pesan tidak disimpan dan tidak dikirim keluar perangkat. Daftar kata kunci dikelola lokal di dashboard.

**Rationale**: Memakai mekanisme kata kunci dan event yang sudah ada. Menyimpan hanya event memenuhi FR-058 dan FR-060.

**Alternatives considered**: (a) Simpan seluruh pesan: melanggar privasi. (b) Kirim teks ke server analisis: melanggar Prinsip II dan FR-060. (c) Tanpa aplikasi target: deteksi terlalu luas.

## 18. Tangkapan Layar Obrolan AI

**Decision**: Kecocokan kata kunci pada aplikasi obrolan AI dapat memicu tangkapan layar. Tangkapan memakai `MediaProjection` dengan consent eksplisit, disimpan terenkripsi di `opg-core::media`, dan dihapus setelah 30 hari. Hanya tangkapan dari kecocokan kata kunci yang dicatat.

**Rationale**: `MediaProjection` menampilkan indikator OS. Consent dan retensi membatasi penyalahgunaan. Menyimpan terenkripsi memenuhi FR-059.

**Alternatives considered**: (a) Tangkapan diam-diam: melanggar FR-037 dan FR-059. (b) Simpan teks obrolan: risiko privasi lebih besar. (c) Tanpa bukti visual: tidak memenuhi FR-059.

## 19. Blokir Panggilan dan SMS

**Decision**: Perluas `CallGuardService` dengan keputusan dari `opg-core::policy`: daftar izin, daftar blokir, dan deteksi spam. Nomor darurat selalu dikecualikan. SMS memakai peran SMS bawaan bila tersedia. Setiap upaya blokir tercatat di audit log dan terlihat oleh anak serta orang tua. Bila peran tidak tersedia, status ditampilkan best-effort.

**Rationale**: `CallScreeningService` adalah API resmi untuk memblokir panggilan. Pengecualian darurat wajib (FR-062). Visibilitas anak memenuhi FR-063.

**Alternatives considered**: (a) Blokir semua nomor tak dikenal: dapat memblokir nomor darurat. (b) Tanpa audit: tidak memenuhi FR-063. (c) Modul root: melanggar batas produk.
