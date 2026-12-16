# Feature Specification: Mesin Kebijakan M2 dan Penegakan Android

**Feature Branch**: `002-m2-policy-engine`

**Created**: 2026-12-15

**Status**: Implemented; validasi perangkat tertunda

**Input**: User description: "M2 policy engine dan enforcement Android untuk Pagari Saja"

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Aturan orang tua diputuskan sama di semua platform (Priority: P1)

Orang tua menetapkan aplikasi terblokir, batas waktu harian per aplikasi, domain terblokir, aturan panggilan, dan kata kunci di dashboard. Perangkat anak menegakkan aturan itu. Keputusan dibuat oleh satu mesin kebijakan bersama, bukan salinan logika per platform.

**Why priority**: Logika kebijakan saat ini tersebar dan hanya ada di Android. Fitur M2 tidak dapat dipakai ulang oleh platform lain sebelum keputusan menjadi satu sumber.

**Independent Test**: Beri satu set aturan dan masukan yang sama ke mesin kebijakan. Bandingkan keputusan dengan perilaku Android saat ini pada semua kasus uji.

**Acceptance Scenarios**:

1. **Given** aplikasi terblokir dan aplikasi itu dibuka, **When** aturan berlaku, **Then** mesin memutuskan aplikasi harus ditutup.
2. **Given** batas waktu harian 30 menit dan waktu pakai hari ini 30 menit, **When** aplikasi dibuka, **Then** mesin memutuskan aplikasi harus ditutup.
3. **Given** batas waktu 30 menit dan waktu pakai 29 menit, **When** aplikasi dibuka, **Then** mesin mengizinkan aplikasi tetap terbuka.
4. **Given** domain terblokir dan subdomainnya dibuka, **When** domain diperiksa, **Then** mesin memblokir domain itu dengan aturan pencocokan yang sama seperti sekarang.
5. **Given** nomor ada di daftar blokir, **When** panggilan masuk, **Then** mesin memutuskan panggilan ditolak.
6. **Given** mode hanya-izinkan aktif dan nomor tidak ada di daftar izin, **When** panggilan masuk, **Then** mesin memutuskan panggilan ditolak.
7. **Given** kata kunci terdaftar dan teks memuat kata itu, **When** teks dipindai, **Then** mesin mengembalikan peringatan dengan kata kunci yang cocok.

---

### User Story 2 - Jadwal downtime ditegakkan (Priority: P2)

Orang tua menetapkan rentang jam, misalnya 21.00 sampai 06.30. Pada rentang itu, perangkat anak menutup aplikasi yang tidak selalu-diizinkan.

**Why priority**: Downtime adalah bagian M2 di dokumen arsitektur. Fitur ini belum ada di kode mana pun.

**Independent Test**: Tetapkan jadwal, ubah jam perangkat ke dalam dan ke luar rentang, lalu buka aplikasi. Periksa keputusan mesin dan aksi penutupan.

**Acceptance Scenarios**:

1. **Given** jadwal 21.00-06.30 dan jam perangkat 22.00, **When** aplikasi tidak selalu-diizinkan dibuka, **Then** aplikasi ditutup.
2. **Given** jadwal 21.00-06.30 dan jam perangkat 06.30, **When** aplikasi dibuka, **Then** aplikasi diizinkan.
3. **Given** jadwal aktif dan aplikasi ada di daftar selalu-diizinkan, **When** aplikasi dibuka, **Then** aplikasi tetap terbuka.
4. **Given** jadwal hanya di Sabtu dan jam perangkat Jumat, **When** aplikasi dibuka, **Then** jadwal tidak berlaku.
5. **Given** rentang melewati tengah malam, **When** jam perangkat 01.00, **Then** jadwal tetap berlaku.

---

### User Story 3 - Perubahan aturan berlaku tanpa mulai ulang (Priority: P2)

Orang tua mengubah aturan di dashboard. Perangkat anak menerima aturan baru lewat sinkronisasi.

**Why priority**: Aturan basi membuat kontrol orang tua tidak dapat diandalkan.

**Independent Test**: Kirim aturan baru saat aplikasi berjalan. Periksa keputusan berubah tanpa restart.

**Acceptance Scenarios**:

1. **Given** aplikasi berjalan dengan aturan lama, **When** aturan baru diterima, **Then** keputusan berikutnya memakai aturan baru.
2. **Given** perangkat tidak terhubung, **When** aplikasi dimulai ulang, **Then** aturan baik terakhir dari cache tetap dipakai.
3. **Given** muatan aturan rusak atau tidak dikenal, **When** sinkronisasi berjalan, **Then** perangkat menolak muatan itu dan mempertahankan aturan baik terakhir.

---

### User Story 4 - Aksi penegakan tetap bekerja saat gagal (Priority: P3)

Penegakan di perangkat gagal sebagian. Anak tidak boleh terkunci dari semua aplikasi, dan orang tua harus melihat kegagalan.

**Why priority**: Kebijakan yang gagal harus gagal aman. Ini melindungi anak dan orang tua.

**Independent Test**: Matikan izin atau kemampuan penegakan satu per satu. Periksa aplikasi tetap bisa dipakai dan kegagalan tercatat.

**Acceptance Scenarios**:

1. **Given** izin aksesibilitas mati, **When** jadwal blokir berlaku, **Then** perangkat tetap dapat dipakai dan dashboard menerima status gagal.
2. **Given** penangguhan Device Owner gagal, **When** mesin memutuskan aplikasi harus ditutup, **Then** aksi pulang ke layar utama tetap dicoba.
3. **Given** batas waktu tercapai, **When** orang tua menambah batas, **Then** aplikasi dapat dibuka lagi tanpa pairing ulang.

---

### Edge Cases

- Batas waktu 0 menit berarti aplikasi langsung ditutup saat dibuka.
- Waktu pakai melewati batas karena pencatatan terlambat tetap dianggap melewati batas.
- Pergantian hari memakai tengah malam waktu lokal perangkat.
- Perubahan zona waktu atau jam mundur tidak boleh membuka blokir yang sedang aktif.
- Daftar aturan kosong berarti tidak ada blokir, kecuali mode hanya-izinkan panggilan.
- Daftar izin dan daftar blokir panggilan beririsan: daftar blokir menang.
- Domain dengan huruf besar, port, atau titik di depan dicocokkan dengan aturan yang sama seperti sekarang.
- Kata kunci kosong atau hanya tanda baca tidak memicu peringatan.
- Aplikasi selalu-diizinkan tetap terbuka saat downtime, tetapi batas waktu hariannya tetap berlaku.
- Dua jadwal downtime beririsan dihitung satu blokir.
- Aturan dengan nilai negatif atau tipe salah ditolak seluruhnya.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Sistem HARUS menyimpan satu model aturan bersama: aplikasi terblokir, batas waktu harian per aplikasi, domain terblokir, kata kunci, aturan panggilan, kapabilitas, jadwal downtime, dan aplikasi selalu-diizinkan.
- **FR-002**: Mesin kebijakan bersama HARUS memutuskan blokir aplikasi dan batas waktu dari data aturan dan waktu pakai yang sudah dihitung pemanggil.
- **FR-003**: Mesin kebijakan HARUS mencocokkan domain dan subdomain dengan perilaku yang sama seperti versi Android saat ini.
- **FR-004**: Mesin kebijakan HARUS memutuskan penolakan panggilan dari daftar blokir, daftar izin, dan mode hanya-izinkan.
- **FR-005**: Mesin kebijakan HARUS menemukan kata kunci dengan normalisasi dan batas kata yang sama seperti versi Android saat ini.
- **FR-006**: Mesin kebijakan HARUS menilai jadwal downtime dari jam lokal perangkat dan hari, termasuk rentang yang melewati tengah malam.
- **FR-007**: Aplikasi selalu-diizinkan HARUS mengecualikan aplikasi dari downtime, tetapi tidak dari blokir eksplisit atau batas waktu.
- **FR-008**: Perangkat Android HARUS memakai keputusan mesin untuk menutup atau menangguhkan aplikasi lewat layanan aksesibilitas dan Device Owner.
- **FR-009**: Perangkat Android HARUS tetap memakai layanan sistem untuk membaca aplikasi aktif, waktu pakai, panggilan, SMS, lokasi, dan menyimpan cache aturan.
- **FR-010**: Perangkat HARUS menerapkan aturan baru setelah sinkronisasi tanpa mulai ulang proses.
- **FR-011**: Perangkat HARUS menolak muatan aturan yang rusak atau bertipe salah, lalu mempertahankan aturan baik terakhir.
- **FR-012**: Perangkat HARUS mempertahankan aturan baik terakhir saat luring dan saat proses dimulai ulang.
- **FR-013**: Dashboard HARUS dapat membaca dan menulis jadwal downtime dan aplikasi selalu-diizinkan.
- **FR-014**: Perangkat HARUS melaporkan kegagalan penegakan ke dashboard tanpa memblokir seluruh perangkat.
- **FR-015**: Semua keputusan yang ada saat ini di Android HARUS menghasilkan keputusan yang sama setelah dipindah ke mesin bersama. Perbedaan perilaku hanya boleh terjadi untuk fitur baru di spec ini.

### Key Entities

- **Aturan Keluarga**: Satu set kebijakan untuk satu perangkat anak. Berisi aplikasi terblokir, batas waktu harian, domain terblokir, kata kunci, aturan panggilan, kapabilitas, jadwal downtime, dan aplikasi selalu-diizinkan.
- **Batas Waktu Harian**: Batas menit per aplikasi per hari lokal.
- **Aturan Panggilan**: Daftar blokir, daftar izin, dan penanda hanya-izinkan.
- **Jadwal Downtime**: Hari berlaku, jam mulai, jam selesai, dan penanda aktif.
- **Keputusan Penegakan**: Aksi: izinkan, tutup, tangguhkan, tolak, atau peringatan. Disertai alasan.
- **Pemakaian Harian**: Total menit pakai per aplikasi untuk hari lokal berjalan.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Semua kasus uji perilaku lama (blokir aplikasi, batas waktu, domain, panggilan, kata kunci) menghasilkan keputusan yang sama, 100% tanpa regresi.
- **SC-002**: Keputusan kebijakan untuk satu permintaan selesai di bawah 5 milidetik di perangkat kelas menengah, tanpa membaca penyimpanan atau sensor.
- **SC-003**: Perubahan aturan yang diterima berlaku untuk keputusan berikutnya tanpa mulai ulang aplikasi.
- **SC-004**: Muatan aturan rusak tidak pernah mengganti aturan baik terakhir.
- **SC-005**: Jadwal downtime ditegakkan tepat di batas mulai dan selesai, termasuk rentang lewat tengah malam, pada semua kombinasi hari.
- **SC-006**: Kegagalan satu izin penegakan tidak membuat perangkat tidak dapat dipakai.

## Assumptions

- Sumber aturan tetap dashboard orang tua yang ada. Spec ini hanya menambah penulis jadwal downtime dan daftar aplikasi selalu-diizinkan.
- Aturan perangkat disimpan dan disinkronkan seperti sekarang. Format muatan boleh diperluas, tetapi aturan lama harus tetap terbaca.
- Jam perangkat dipakai untuk downtime dan pergantian hari. Spec ini tidak menambah sinkronisasi waktu dari dashboard.
- Batas waktu harian dihitung dari waktu pakai yang sudah dicatat perangkat. Mesin tidak mengukur waktu sendiri.
- Mode hanya-izinkan panggilan sudah ada dan tidak berubah arti.
- Penegakan Android tetap memakai izin dan mekanisme yang sudah ada: layanan aksesibilitas, Device Owner, dan pembaca pesan.
- Platform selain Android belum perlu penegakan di spec ini. Mesin bersama harus dapat dipakai platform lain nanti.
