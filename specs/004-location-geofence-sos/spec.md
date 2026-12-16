# Feature Specification: Lokasi, Geofence, dan SOS

**Feature Branch**: `004-location-geofence-sos`

**Created**: 2026-12-16

**Status**: Implemented; validasi perangkat tertunda

**Input**: User description: "M5: lokasi anak dengan izin eksplisit, geofence, dan SOS dengan cadangan SMS, mengikuti rencana fitur Pagari Saja."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Orang tua melihat lokasi terakhir (Priority: P1)

Orang tua mengaktifkan berbagi lokasi dari dashboard. Anak menerima permintaan izin Android. Setelah izin diberikan, dashboard menampilkan lokasi terakhir anak, waktu pengambilan, dan status izin. Bila izin dicabut, dashboard menampilkan status itu, bukan lokasi lama tanpa peringatan.

**Why this priority**: Tanpa lokasi dasar, geofence dan konteks SOS tidak punya data.

**Independent Test**: Nyalakan perangkat uji, berikan izin lokasi, kirim satu sampel, dan pastikan dashboard menampilkannya. Cabut izin, kirim ulang, dan pastikan ditolak dengan status jelas.

**Acceptance Scenarios**:

1. **Given** izin lokasi belum diberikan, **When** orang tua mengaktifkan lokasi, **Then** anak melihat permintaan izin dan tidak ada lokasi yang dikirim sebelum izin diberikan.
2. **Given** izin diberikan, **When** anak berpindah lokasi, **Then** dashboard menampilkan lokasi terbaru beserta waktunya.
3. **Given** izin dicabut di tengah, **When** pengiriman berikutnya terjadi, **Then** dashboard menampilkan "izin dicabut" dan berhenti meminta lokasi.

---

### User Story 2 - Geofence memberi tahu masuk dan keluar (Priority: P2)

Orang tua membuat zona melingkar bernama (misalnya "Sekolah") dengan titik dan radius. Anak mengevaluasi lokasi terhadap zona secara lokal. Dashboard menerima peristiwa masuk dan keluar, masing-masing sekali per transisi, dan menampilkannya di riwayat.

**Why this priority**: Zona mengubah lokasi mentah menjadi peristiwa yang berguna tanpa memantau terus-menerus.

**Independent Test**: Buat satu zona, kirim sampel di luar lalu di dalam lalu di luar, dan pastikan dua peristiwa dengan urutan benar.

**Acceptance Scenarios**:

1. **Given** zona "Sekolah" ada, **When** sampel pertama sudah di dalam, **Then** tidak ada peristiwa masuk palsu; status awal disimpan diam-diam.
2. **Given** anak di luar zona, **When** anak masuk, **Then** satu peristiwa `enter` tercatat dan dikirim.
3. **Given** anak di dalam zona, **When** anak keluar, **Then** satu peristiwa `exit` tercatat dan dikirim.
4. **Given** dua zona bertumpuk, **When** anak ada di irisan, **Then** tiap zona menghasilkan peristiwanya sendiri.

---

### User Story 3 - SOS sampai ke orang tua (Priority: P3)

Anak menekan tombol SOS di aplikasi. Semua perangkat orang tua yang dipasangkan menerima peringatan berisi nama perangkat, waktu, dan lokasi terakhir bila tersedia. Bila saluran data tidak tersedia, aplikasi mengirim SMS singkat ke nomor darurat yang dikonfigurasi orang tua.

**Why this priority**: Keselamatan adalah alasan utama produk, tetapi bergantung pada lokasi dan kanal yang sudah ada.

**Independent Test**: Tekan SOS dengan dashboard terhubung, pastikan peringatan masuk. Matikan jaringan data, tekan lagi, pastikan SMS terkirim ke nomor uji.

**Acceptance Scenarios**:

1. **Given** dashboard terhubung, **When** anak menekan SOS, **Then** semua perangkat orang tua yang dipasangkan menerima peringatan dalam waktu singkat.
2. **Given** data tidak tersedia dan nomor darurat diatur, **When** anak menekan SOS, **Then** SMS singkat terkirim.
3. **Given** data dan nomor darurat tidak tersedia, **When** anak menekan SOS, **Then** aplikasi menampilkan status gagal yang jelas dan menyimpan percobaan untuk dikirim ulang.
4. **Given** SOS ditekan berulang dalam waktu dekat, **When** dikirim, **Then** tidak ada banjir peringatan; pengiriman ulang dibatasi.

### Edge Cases

- Izin lokasi "hanya saat dipakai" dicabut saat aplikasi di latar belakang.
- Lokasi mati atau GPS tidak tersedia; kirim lokasi terakhir dengan penanda kedaluwarsa.
- Zona terlalu kecil atau radius nol; tolak saat dibuat.
- Anak berada tepat di batas radius; pakai histeresis agar tidak bolak-balik.
- Dua orang tua dipasangkan; keduanya menerima SOS.
- SMS gagal karena tidak ada sinyal atau nomor kosong; simpan percobaan.
- Waktu perangkat anak salah; dashboard menandai waktu yang jauh di masa depan.
- Lokasi palsu (mock location) terdeteksi; tandai sampel sebagai tidak tepercaya bila Android mengizinkan deteksi.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Sistem HARUS hanya mengaktifkan pelacakan lokasi setelah izin eksplisit pengguna di perangkat anak dan izin OS yang berlaku.
- **FR-002**: Sistem HARUS menampilkan indikator OS (notifikasi layanan depan) selama lokasi dipakai.
- **FR-003**: Sistem HARUS menyimpan sampel lokasi sebagai catatan `location` di penyimpanan terenkripsi M3, dengan retensi bawaan 7 hari.
- **FR-004**: Sistem HARUS mengirim lokasi lewat saluran terenkripsi yang sudah dipasangkan; tidak ada unggahan ke server pihak ketiga.
- **FR-005**: Sistem HARUS berhenti meminta lokasi saat izin dicabut dan melaporkan status itu ke dashboard.
- **FR-006**: Sistem HARUS membatasi frekuensi: minimal 60 detik antar sampel saat bergerak, atau jarak 50 meter, mana yang lebih dulu; sampel diam boleh lebih jarang.
- **FR-007**: Pengguna HARUS dapat membuat, mengubah, dan menghapus zona melingkar bernama dengan radius lebih dari nol.
- **FR-008**: Perangkat anak HARUS mengevaluasi zona secara lokal dan mengirim peristiwa masuk/keluar satu kali per transisi.
- **FR-009**: Sistem HARUS menyimpan peristiwa geofence sebagai catatan `event`, dengan ketahanan terhadap osilasi di batas radius.
- **FR-010**: SOS HARUS mengirim ke semua perangkat orang tua yang dipasangkan: nama perangkat, waktu, dan lokasi terakhir bila ada.
- **FR-011**: SOS HARUS memakai SMS sebagai cadangan ke nomor darurat yang dikonfigurasi, dengan isi singkat tanpa koordinat.
- **FR-012**: Sistem HARUS membatasi pengiriman SOS berulang dan menyimpan percobaan yang gagal untuk dikirim ulang.
- **FR-013**: Dashboard HARUS menampilkan lokasi terakhir, waktu, status izin, daftar zona, dan riwayat peristiwa.
- **FR-014**: Sistem TIDAK BOLEH menyimpan isi pesan, media, atau sampel lokasi mentah di log.
- **FR-015**: Pengguna HARUS dapat mematikan pelacakan dan menghapus data lokasi dari dashboard.

### Key Entities

- **LocationSample**: token perangkat, lintang, bujur, akurasi meter, waktu UTC, sumber (GPS/jaringan), penanda tepercaya.
- **Zone**: nama, lintang, bujur, radius meter, aktif atau tidak.
- **GeofenceEvent**: nama zona, jenis `enter` atau `exit`, waktu, token perangkat.
- **SosAlert**: id, token perangkat, waktu, lokasi terakhir opsional, status kirim (terkirim/gagal/tertunda), kanal (data/SMS).
- **EmergencyContact**: nomor telepon orang tua, label, hanya dipakai untuk SOS.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Lokasi terbaru tampil di dashboard dalam 10 detik setelah sampel diterima di jaringan lokal.
- **SC-002**: Peristiwa geofence tampil dalam 30 detik setelah transisi.
- **SC-003**: SOS sampai ke dashboard dalam 10 detik bila data tersedia, atau SMS terkirim dalam 60 detik bila cadangan dipakai.
- **SC-004**: Tidak ada teks pesan, media, atau koordinat yang muncul di SMS cadangan atau log.
- **SC-005**: Dengan lokasi aktif, konsumsi baterai tambahan di bawah 5 persen per jam pada perangkat uji menengah.
- **SC-006**: Setelah izin dicabut, tidak ada sampel lokasi baru yang tersimpan atau terkirim.

## Assumptions

- Transport pairing dan enkripsi sudah ada dari M0-M2.
- Penyimpanan terenkripsi dan retensi sudah ada dari M3.
- Aplikasi anak berjalan sebagai layanan depan dengan izin lokasi dari pengguna.
- Nomor darurat SMS dikonfigurasi orang tua; tanpa nomor itu, SOS hanya lewat data.
- Dashboard adalah konsumen utama; tampilan Android untuk anak mengikuti setelah backend.

## Dependencies

- M0-M3 selesai dan digabung.
- Izin Android `ACCESS_FINE_LOCATION`, `ACCESS_BACKGROUND_LOCATION` bila diperlukan, `SEND_SMS` untuk cadangan.
- Dashboard sudah memiliki tipe `Zone` dan `GeofenceEvent`.
