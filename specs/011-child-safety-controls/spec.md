# Feature Specification: Kontrol Keamanan Anak

**Feature Branch**: `011-child-safety-controls`

**Created**: 2026-12-18

**Status**: Draft

**Input**: User description: "Fitur nya saya mau sama seperti airdroid, dan tambahkan blokir iklan dan situs porno untuk apk anak."

## Clarifications

### Session 2026-12-18

- Q: Untuk v1, cakupan paritas AirDroid mana yang wajib? → A: Paritas penuh, termasuk metadata komunikasi dan akses jarak jauh.
- Q: Platform perangkat anak mana yang wajib untuk v1? → A: Android child saja. iOS hanya untuk dashboard orang tua.
- Q: Apakah orang tua harus bisa mengakses perangkat anak dari luar jaringan lokal? → A: Remote wajib melalui jaringan milik pengguna, tanpa server pengembang.
- Q: Apakah anak selalu melihat indikator saat pemantauan atau akses jarak jauh aktif? → A: Mode senyap dengan persetujuan wali. Indikator sistem operasi tidak boleh disembunyikan.
- Q: Bagaimana orang tua memulihkan akses jika kredensial hilang? → A: Kode pemulihan dan perangkat orang tua kedua.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Pasang perlindungan dan saring konten (Priority: P1)

Orang tua memasangkan perangkat anak, membuat kredensial orang tua, lalu menyalakan profil perlindungan. Aplikasi anak dan semua browser menyaring situs porno dan domain iklan. Anak melihat halaman blokir yang jelas. Anak tidak dapat mematikan perlindungan tanpa kredensial orang tua.

**Why this priority**: Ini inti nilai keamanan. Tanpa penyaringan dan perlindungan anti-bypass, fitur lain hanya pengawasan.

**Independent Test**: Pasangkan dua perangkat uji. Buka 20 domain porno uji dan 20 halaman beriklan dari 5 browser serta 5 aplikasi anak. Pastikan domain porno diblokir, iklan berkurang, dan konten utama tetap tampil. Coba matikan perlindungan tanpa kredensial.

**Acceptance Scenarios**:

1. **Given** perangkat anak belum terpasang, **When** orang tua memasangkan dengan kode sekali pakai, **Then** perangkat muncul di dashboard dan profil perlindungan default aktif.
2. **Given** profil aktif, **When** aplikasi anak meminta domain porno, **Then** permintaan diblokir dan halaman blokir tampil.
3. **Given** profil aktif, **When** aplikasi anak memuat domain iklan, **Then** iklan diblokir tanpa merusak konten utama.
4. **Given** anak mencoba mematikan perlindungan, **When** kredensial salah, **Then** perlindungan tetap aktif dan percobaan dicatat.
5. **Given** perangkat tidak punya internet, **When** daftar terakhir masih tersedia, **Then** penyaringan porno tetap berjalan.

---

### User Story 2 - Atur aplikasi dan waktu layar (Priority: P2)

Orang tua memilih aplikasi yang boleh dipakai, membuat jadwal, dan menetapkan batas harian. Anak menerima peringatan sebelum batas. Setelah batas tercapai, aplikasi diblokir dengan halaman yang menjelaskan alasannya.

**Why this priority**: Mengatur akses aplikasi dan waktu layar adalah kebutuhan parental control yang paling sering dipakai.

**Independent Test**: Blokir satu aplikasi uji, buat jadwal satu menit, dan habiskan batasnya. Pastikan peringatan muncul, lalu blokir muncul. Pastikan pengecualian sementara dari orang tua bekerja.

**Acceptance Scenarios**:

1. **Given** daftar aplikasi anak, **When** orang tua memblokir satu aplikasi, **Then** aplikasi itu tidak dapat dibuka.
2. **Given** batas harian 30 menit, **When** anak memakai aplikasi 25 menit, **Then** peringatan muncul.
3. **Given** batas tercapai, **When** anak membuka aplikasi, **Then** halaman blokir muncul.
4. **Given** orang tua memberi pengecualian 10 menit, **When** anak membuka aplikasi, **Then** aplikasi dapat dipakai sampai pengecualian berakhir.
5. **Given** perangkat reboot atau jam diubah, **When** anak membuka aplikasi, **Then** batas yang sudah terpakai tetap dihitung.

---

### User Story 3 - Lihat laporan dan sesuaikan aturan (Priority: P3)

Orang tua melihat ringkasan pemakaian, jumlah blokir per kategori, status perlindungan, dan kondisi perangkat. Orang tua dapat menambah domain yang diizinkan atau diblokir. Laporan tidak menyimpan URL lengkap.

**Why this priority**: Orang tua perlu bukti bahwa perlindungan bekerja dan perlu menyesuaikan aturan saat ada kesalahan klasifikasi.

**Independent Test**: hasilkan pemakaian dan blokir buatan. Pastikan dashboard menampilkan kategori, hitungan, dan status. Ubah allowlist, lalu pastikan perubahan berlaku pada perangkat anak.

**Acceptance Scenarios**:

1. **Given** perangkat anak aktif, **When** orang tua membuka dashboard, **Then** status terlindungi, baterai, dan konektivitas tampil.
2. **Given** ada blokir, **When** orang tua membuka laporan, **Then** jumlah per kategori tampil tanpa URL lengkap.
3. **Given** domain sah diblokir, **When** orang tua menambahkannya ke allowlist, **Then** domain itu dapat diakses dalam 60 detik.
4. **Given** data retensi 30 hari, **When** data lebih tua dari 30 hari, **Then** data dihapus.
5. **Given** orang tua meminta ekspor, **When** proses selesai, **Then** berkas ekspor tidak memuat URL lengkap.
6. **Given** perangkat anak memakai data seluler dan Wi-Fi, **When** orang tua membuka laporan, **Then** ringkasan penggunaan kuota per aplikasi tampil.

---

### User Story 4 - Lokasi, geofence, dan SOS (Priority: P4)

Orang tua melihat lokasi terakhir, membuat area aman, dan menerima notifikasi saat anak keluar atau masuk area. Anak dapat menekan tombol SOS. Indikator sistem operasi tetap terlihat saat lokasi dipakai.

**Why this priority**: Fitur keselamatan darurat penting, tetapi bergantung pada izin dan kepercayaan yang lebih besar.

**Independent Test**: Set izin lokasi, buat geofence kecil, lalu simulasikan keluar area. Pastikan alert masuk. Tekan SOS dan pastikan lokasi serta waktu diterima orang tua.

**Acceptance Scenarios**:

1. **Given** izin lokasi aktif, **When** orang tua membuka peta, **Then** lokasi terakhir dan waktunya tampil.
2. **Given** geofence aktif, **When** anak keluar area, **Then** orang tua menerima alert.
3. **Given** anak menekan SOS, **When** koneksi data tersedia, **Then** orang tua menerima lokasi dan waktu.
4. **Given** koneksi data tidak tersedia, **When** anak menekan SOS, **Then** sistem mencoba jalur cadangan dan menampilkan status pengiriman.
5. **Given** izin lokasi dicabut, **When** orang tua membuka peta, **Then** dashboard menampilkan status izin hilang, bukan lokasi palsu.
6. **Given** izin lokasi aktif, **When** anak bergerak, **Then** posisi terbaru tampil dengan latensi maksimal 60 detik.
7. **Given** riwayat perjalanan tersimpan, **When** orang tua membuka riwayat, **Then** rute 30 hari terakhir tampil dan dapat dihapus.

### User Story 5 - Komunikasi dan akses jarak jauh (Priority: P5)

Orang tua dapat melihat metadata komunikasi dan meminta akses jarak jauh. Mode senyap dapat aktif dengan persetujuan wali yang tercatat. Indikator sistem operasi tetap berlaku. Setiap sesi jarak jauh dibatasi waktu dan dicatat.

**Why this priority**: Ini bagian paritas penuh yang diminta. Dampak privasinya paling besar, jadi butuh kontrol paling ketat.

**Independent Test**: Minta sesi kamera, mikrofon, dan layar jarak jauh. Pastikan indikator sistem operasi yang diwajibkan tetap tampil, sesi berakhir otomatis, dan catatan sesi tersimpan. Cabut izin di tengah sesi dan pastikan sesi berhenti.

**Acceptance Scenarios**:

1. **Given** izin sistem tersedia dan mode senyap aktif, **When** orang tua meminta sesi jarak jauh, **Then** indikator sistem operasi tetap tampil dan sesi berjalan sesuai mode.
2. **Given** sesi berjalan, **When** orang tua menutup sesi atau batas waktu tercapai, **Then** kamera, mikrofon, dan layar berhenti.
3. **Given** anak mencabut izin, **When** sesi sedang berjalan, **Then** sesi berhenti dan orang tua menerima pesan kegagalan.
4. **Given** orang tua membuka riwayat komunikasi, **When** data tersedia, **Then** metadata tampil dan isi pesan disembunyikan secara bawaan.
5. **Given** orang tua meminta isi pesan, **When** kredensial dan persetujuan sah tersedia, **Then** isi ditampilkan dan akses dicatat.
6. **Given** sesi kamera aktif, **When** orang tua memilih kamera depan atau belakang, **Then** sumber kamera berganti dan tetap tercatat.
7. **Given** kata kunci aktif, **When** pesan media sosial memuat kata kunci, **Then** hanya event kecocokan yang disimpan, bukan isi pesan.
8. **Given** aplikasi obrolan AI memicu kata kunci, **When** consent aktif, **Then** tangkapan layar dibuat, dienkripsi, dan dapat dihapus.
9. **Given** nomor tak dikenal atau spam diblokir, **When** panggilan atau SMS masuk, **Then** panggilan ditolak dan nomor darurat tetap lolos.

### Edge Cases

- Anak menyalakan VPN, DNS privat, atau proxy untuk melewati penyaringan.
- Anak memakai browser baru, browser tersembunyi, atau mode incognito.
- Anak mencabut izin, menghapus data, atau menghapus aplikasi.
- Pembaruan daftar filter gagal atau daftar tidak tersedia.
- Domain sah atau aplikasi penting ikut diblokir.
- Ada dua anak dengan profil dan jadwal berbeda.
- Penyimpanan penuh, baterai lemah, atau perangkat mati mendadak.
- SOS ditekan tanpa jaringan.
- Jam perangkat diubah atau zona waktu berganti.
- Orang tua dan anak tidak berada di jaringan yang sama.
- Jaringan pengguna untuk akses remote terputus atau berubah alamat.
- Kode pemulihan hilang dan perangkat orang tua kedua tidak tersedia.
- Anak menelepon nomor darurat saat blokir panggilan aktif.
- Aplikasi tidak mendapat izin Call Screening atau peran SMS bawaan.
- Kata kunci cocok pada konteks yang tidak berbahaya.
- Tangkapan layar obrolan AI berisi data sensitif.
- Lokasi real-time menghabiskan baterai atau izin dicabut.

## Requirements *(mandatory)*

### Functional Requirements

**Pairing dan kepercayaan**

- **FR-001**: Orang tua MUST dapat memasangkan satu atau lebih perangkat anak dengan kode sekali pakai, tanpa akun cloud.
- **FR-002**: Pairing MUST membangun kepercayaan dua arah. Perangkat yang tidak dipasangkan tidak boleh membaca atau mengubah kebijakan.
- **FR-003**: Orang tua MUST dapat menetapkan kredensial orang tua. Anak MUST NOT dapat melakukan perubahan sensitif tanpa kredensial itu. Pemulihan MUST memakai kode pemulihan atau perangkat orang tua kedua yang sudah dipasangkan.
- **FR-004**: Perangkat anak MUST menampilkan indikator perlindungan aplikasi. Dalam mode senyap, indikator aplikasi tidak ditampilkan. Mode senyap MUST memerlukan persetujuan wali yang tercatat. Sistem MUST NOT mencoba menyembunyikan indikator sistem operasi.
- **FR-005**: Orang tua MUST menerima alert saat perlindungan dimatikan, izin dicabut, aplikasi dihapus, atau bypass dicoba.
- **FR-006**: Fungsi inti MUST berjalan di jaringan lokal. Akses dari luar jaringan lokal MUST berfungsi melalui jaringan milik pengguna, tanpa server pengembang.

**Penyaringan konten dan iklan**

- **FR-007**: Sistem MUST menyaring permintaan web dari semua aplikasi anak dan browser yang dipantau, termasuk browser tertanam dan mode privat.
- **FR-008**: Sistem MUST memblokir konten porno secara bawaan.
- **FR-009**: Sistem MUST memblokir domain iklan dan pelacak secara bawaan. Sistem MUST menyediakan allowlist per aplikasi saat pemblokiran merusak fungsi utama.
- **FR-010**: Orang tua MUST dapat memilih kategori, menambah domain yang diizinkan, menambah domain yang diblokir, dan menetapkan kebijakan per aplikasi.
- **FR-011**: Anak MUST melihat halaman blokir dengan alasan kategori dan tombol permintaan pengecualian.
- **FR-012**: Orang tua MUST dapat menyetujui pengecualian dengan kredensial. Pengecualian MUST dapat dibatasi waktu.
- **FR-013**: Sistem MUST NOT mengirim URL yang diminta keluar dari perangkat. Laporan hanya berisi kategori dan hitungan.
- **FR-014**: Pembaruan daftar filter MUST berasal dari sumber tepercaya, diverifikasi, dan diterapkan secara atomik. Daftar terakhir yang valid MUST tetap dipakai saat pembaruan gagal.
- **FR-015**: Jika tidak ada daftar filter sama sekali, sistem MUST memblokir akses web di perangkat anak sampai daftar tersedia, dan MUST memberi tahu orang tua.
- **FR-016**: Pemblokiran iklan bersifat best-effort. Sistem MUST menampilkan bahwa sebagian iklan mungkin lolos.
- **FR-017**: Sistem MUST mendeteksi dan melaporkan upaya bypass lewat VPN, DNS privat, proxy, browser alternatif, atau upaya mematikan perlindungan.
- **FR-018**: Aplikasi baru MUST mengikuti kebijakan aktif dalam 60 detik setelah terpasang.

**Kontrol aplikasi dan waktu layar**

- **FR-019**: Orang tua MUST dapat mengizinkan atau memblokir setiap aplikasi.
- **FR-020**: Orang tua MUST dapat menetapkan batas harian dan jadwal pemakaian.
- **FR-021**: Anak MUST menerima peringatan sebelum batas tercapai.
- **FR-022**: Setelah batas atau jadwal berakhir, aplikasi MUST diblokir dengan halaman yang menjelaskan alasan.
- **FR-023**: Orang tua MUST dapat memberi pengecualian sementara.
- **FR-024**: Hitungan waktu MUST tetap benar setelah reboot, perubahan jam, atau perubahan zona waktu.

**Laporan, privasi, dan status**

- **FR-025**: Dashboard orang tua MUST menampilkan pemakaian per aplikasi, jumlah blokir per kategori, status perlindungan, baterai, dan konektivitas.
- **FR-026**: Laporan MUST NOT menyimpan URL lengkap secara bawaan.
- **FR-027**: Retensi data bawaan MUST 30 hari dan MUST dapat diubah.
- **FR-028**: Orang tua MUST dapat mengekspor dan menghapus data.
- **FR-029**: Data anak MUST tetap di perangkat yang dipasangkan. Tidak boleh ada server pengembang.
- **FR-030**: Alert MUST dikirim dalam waktu dekat di jaringan lokal.
- **FR-031**: Dashboard MUST menampilkan perangkat offline dan waktu sinkronisasi terakhir.

**Lokasi, geofence, dan SOS**

- **FR-032**: Lokasi MUST hanya dipakai dengan izin eksplisit dan indikator sistem operasi yang terlihat.
- **FR-033**: Orang tua MUST melihat lokasi terakhir dan waktu pengambilan.
- **FR-034**: Orang tua MUST dapat membuat geofence dan menerima alert masuk atau keluar.
- **FR-035**: Anak MUST dapat memicu SOS dengan tindakan yang disengaja.
- **FR-036**: SOS MUST mengirim lokasi dan waktu ke perangkat orang tua. Sistem MUST mencoba jalur cadangan bila data tidak tersedia.
- **FR-037**: Sistem MUST NOT membuka kamera, mikrofon, tangkapan layar, atau isi pesan secara diam-diam.

**Ketahanan dan operasi**

- **FR-038**: Perlindungan MUST bertahan setelah reboot.
- **FR-039**: Anak MUST NOT dapat menghapus aplikasi atau data tanpa kredensial orang tua, sejauh platform mengizinkan.
- **FR-040**: Sistem MUST pulih setelah crash tanpa kehilangan kebijakan.
- **FR-041**: Dampak baterai MUST berada dalam anggaran yang diuji.
- **FR-042**: Halaman peringatan dan blokir MUST accessible: pembaca layar, kontras cukup, dan bahasa Indonesia serta Inggris.
- **FR-043**: Orang tua MUST dapat unpair hanya dengan kredensial. Unpair MUST menghapus data lokal setelah konfirmasi.
- **FR-044**: Sistem MUST menyimpan audit log perubahan kebijakan yang terlihat oleh orang tua, dengan retensi 30 hari.

**Komunikasi dan akses jarak jauh**

- **FR-045**: Orang tua MUST dapat melihat metadata notifikasi per aplikasi, dengan sakelar per aplikasi.
- **FR-046**: Orang tua MUST dapat melihat metadata panggilan dan SMS: nomor, waktu, durasi, dan jenis.
- **FR-047**: Isi pesan MUST disembunyikan secara bawaan. Isi pesan hanya boleh ditampilkan setelah kredensial orang tua dan persetujuan yang sah.
- **FR-048**: Sesi kamera, mikrofon, atau layar jarak jauh MUST menghormati indikator sistem operasi. Indikator aplikasi MUST mengikuti mode senyap.
- **FR-049**: Sesi jarak jauh MUST memerlukan kredensial orang tua, dibatasi waktu, dan berakhir otomatis.
- **FR-050**: Setiap sesi jarak jauh MUST tercatat: waktu, jenis, durasi, dan hasil.
- **FR-051**: Dalam mode normal, anak MUST dapat melihat sesi jarak jauh yang aktif. Mode senyap MUST tercatat di audit log.
- **FR-052**: Data komunikasi dan sesi jarak jauh MUST disimpan lokal, terenkripsi, dengan retensi 30 hari, serta dapat diekspor dan dihapus.
- **FR-053**: Mode senyap MUST memerlukan persetujuan wali yang tercatat, dapat dicabut, dan tidak boleh menimpa indikator sistem operasi.

**Lokasi, laporan, dan perlindungan tambahan**

- **FR-054**: Orang tua MUST dapat memilih kamera depan atau belakang selama sesi remote.
- **FR-055**: Laporan MUST menampilkan penggunaan data per aplikasi untuk seluler dan Wi-Fi.
- **FR-056**: Orang tua MUST dapat melihat lokasi real-time selama izin aktif. Indikator sistem operasi MUST tetap terlihat.
- **FR-057**: Orang tua MUST dapat melihat riwayat perjalanan 30 hari dan menghapusnya.
- **FR-058**: Sistem MUST mendeteksi kata kunci yang dikonfigurasi pada konten media sosial dan chat. Hanya event kecocokan yang disimpan secara bawaan.
- **FR-059**: Untuk aplikasi obrolan AI, kecocokan kata kunci MUST dapat memicu tangkapan layar. Tangkapan layar MUST memerlukan consent, dienkripsi, dan dihapus setelah 30 hari.
- **FR-060**: Daftar kata kunci MUST dikelola lokal. Isi pesan MUST NOT dikirim keluar perangkat.
- **FR-061**: Orang tua MUST dapat memblokir panggilan dan SMS dari nomor tak dikenal atau spam. Orang tua MUST dapat mengelola allowlist dan blocklist.
- **FR-062**: Nomor darurat MUST NOT pernah diblokir, termasuk saat mode blokir aktif.
- **FR-063**: Upaya panggilan atau SMS yang diblokir MUST terlihat oleh anak dan orang tua, serta tercatat di audit log.

### Key Entities *(include if feature involves data)*

- **Parent Device**: perangkat orang tua yang memegang kredensial dan dashboard.
- **Child Device**: perangkat anak yang menjalankan perlindungan.
- **Pairing**: hubungan tepercaya antara satu perangkat orang tua dan satu perangkat anak.
- **Protection Profile**: kumpulan kebijakan untuk satu anak.
- **Policy Rule**: aturan kategori, domain, aplikasi, jadwal, atau batas waktu.
- **Filter List**: daftar kategori porno dan iklan yang dapat diperbarui.
- **App Policy**: aturan izin, blokir, dan batas untuk satu aplikasi.
- **Usage Record**: ringkasan pemakaian per aplikasi dan periode.
- **Blocked Event**: catatan kategori, waktu, dan aplikasi. Tanpa URL lengkap.
- **Alert**: pemberitahuan bypass, tamper, geofence, atau SOS.
- **Location Snapshot**: lokasi terakhir beserta waktu dan status izin.
- **Geofence**: area aman dengan aturan masuk dan keluar.
- **SOS Event**: permintaan darurat beserta status pengiriman.
- **Notification Record**: metadata notifikasi dari aplikasi anak, tanpa isi sensitif secara bawaan.
- **Communication Record**: metadata panggilan atau SMS. Isi pesan bersifat opsional dan diaudit.
- **Remote Session**: sesi kamera, mikrofon, atau layar dengan waktu, durasi, dan hasil.
- **Recovery Code**: kode sekali pakai untuk memulihkan akses orang tua.
- **Data Usage Record**: pemakaian data seluler dan Wi-Fi per aplikasi.
- **Location History**: rangkaian titik lokasi untuk riwayat perjalanan.
- **Keyword Rule**: kata kunci lokal dengan kategori dan aplikasi sasaran.
- **Keyword Match**: event kecocokan tanpa isi pesan lengkap.
- **Chat Evidence**: tangkapan layar terenkripsi yang dipicu kata kunci.
- **Call Block Rule**: aturan allowlist, blocklist, dan spam untuk panggilan atau SMS.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Orang tua menyelesaikan pairing dalam kurang dari 3 menit.
- **SC-002**: Minimal 99% dari 100 domain porno uji diblokir di 5 browser dan 5 aplikasi anak.
- **SC-003**: Minimal 80% permintaan iklan diblokir pada 20 halaman uji. Konten utama tetap berfungsi pada minimal 90% halaman.
- **SC-004**: 10 dari 10 upaya bypass gagal tanpa kredensial orang tua. Alert sampai dalam 10 detik di jaringan lokal.
- **SC-005**: Penyaringan tetap berjalan 24 jam offline dengan daftar terakhir.
- **SC-006**: 0 URL yang diminta dikirim keluar perangkat. Hasil ini diverifikasi dengan tangkapan jaringan.
- **SC-007**: Dampak baterai maksimal 5% per 24 jam pada perangkat referensi.
- **SC-008**: Orang tua dapat mengatasi false positive dalam kurang dari 30 detik.
- **SC-009**: Alert geofence sampai dalam 30 detik di jaringan lokal. SOS sampai dalam 2 menit, termasuk jalur cadangan.
- **SC-010**: Penghapusan data selesai dan terverifikasi dalam 24 jam.
- **SC-011**: Orang tua dapat mengetahui status perangkat (terlindungi, offline, atau tamper) dari satu layar.
- **SC-012**: Sesi jarak jauh mulai dalam 10 detik di jaringan lokal dan berakhir otomatis dalam 15 menit.
- **SC-013**: 100% sesi jarak jauh tercatat di audit log. 100% indikator sistem operasi yang diwajibkan tetap tampil.
- **SC-014**: Orang tua dapat mengakses perangkat anak dari luar LAN melalui jaringan pengguna dalam 30 detik setelah koneksi tersedia.
- **SC-015**: Pemulihan akses selesai dalam 5 menit tanpa kehilangan data anak.
- **SC-016**: Laporan penggunaan data berbeda maksimal 5% dari penghitung sistem operasi.
- **SC-017**: Lokasi real-time tampil dengan latensi maksimal 60 detik. Dampak baterai tetap dalam SC-007.
- **SC-018**: Riwayat perjalanan tersimpan 30 hari dan dapat dihapus.
- **SC-019**: 100% panggilan dan SMS darurat tetap lolos saat blokir aktif.
- **SC-020**: Deteksi kata kunci berjalan di perangkat. 0 isi pesan dikirim keluar.
- **SC-021**: 100% tangkapan layar obrolan AI berasal dari kecocokan kata kunci, tercatat, dan dapat dihapus.

## Assumptions

- Target v1 adalah perangkat anak Android. iOS hanya untuk dashboard orang tua.
- Dashboard orang tua berjalan di desktop dan Android.
- Produk bersifat local-first dengan pairing di jaringan lokal. Remote wajib melalui jaringan milik pengguna. Tidak ada akun cloud atau server pengembang.
- Pemilik perangkat anak memberi izin sistem operasi yang diperlukan saat setup. Produk tidak melakukan root atau eksploitasi.
- Daftar konten porno dan iklan disertakan dan dapat diperbarui. URL pengguna tidak dikirim ke mana pun.
- Paritas AirDroid untuk v1 mencakup kontrol aplikasi, waktu layar, penyaringan web, laporan, status perangkat, lokasi, geofence, SOS, metadata komunikasi, dan akses jarak jauh.
- Akses kamera, mikrofon, layar, dan isi pesan bergantung pada izin sistem operasi serta hukum yang berlaku. Akses memakai kredensial orang tua. Mode senyap memakai persetujuan wali yang tercatat. Indikator sistem operasi tidak pernah disembunyikan.
- Pemblokiran iklan bersifat best-effort karena dapat merusak aplikasi.
- Orang tua adalah wali sah. Mereka bertanggung jawab atas persetujuan dan pemberitahuan yang berlaku.
- Pairing, penyimpanan, mesin kebijakan, dan dashboard yang sudah ada akan dipakai ulang.
- Satu keluarga dapat memiliki banyak anak dan banyak orang tua.
- Jam perangkat dapat diubah. Karena itu, batas waktu tidak boleh bergantung pada jam dinding.
- Safari tidak tersedia di perangkat anak Android. Uji browser memakai Chrome, Firefox, Edge, dan browser bawaan aplikasi.
- Blokir panggilan dan SMS bergantung pada peran Call Screening, peran SMS bawaan, dan dukungan operator. Nomor darurat selalu dikecualikan.
- Lokasi real-time, tangkapan layar, dan isi pesan memerlukan izin sistem operasi serta consent yang sah.
