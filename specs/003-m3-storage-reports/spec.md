# Feature Specification: Penyimpanan Lokal Terenkripsi dan Laporan (M3)

**Feature Branch**: `003-m3-storage-reports`

**Created**: 2026-12-15

**Status**: Implemented; validasi perangkat tertunda

**Input**: User description: "M3 storage lokal terenkripsi dan laporan untuk Pagari Saja"

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Data tersimpan terenkripsi di perangkat (Priority: P1)

Sebagai orang tua, saya ingin riwayat dan laporan anak tersimpan terenkripsi di perangkat. Hanya perangkat yang memegang rahasia pemasangan yang dapat membaca data itu.

**Why this priority**: Semua fitur lain menulis data ke penyimpanan. Tanpa penyimpanan yang aman, fitur lain tidak punya tempat menyimpan hasil.

**Independent Test**: Tulis satu contoh untuk setiap jenis data lewat `opg-core`. Tutup proses. Pindai berkas di disk untuk mencari teks asli. Buka ulang dengan kunci benar dan bandingkan isi.

**Acceptance Scenarios**:

1. **Given** contoh peristiwa, laporan, riwayat lokasi, riwayat domain, peringatan kata kunci, dan kegagalan penegakan, **When** `opg-core` menyimpannya, **Then** tidak ada teks asli dari contoh itu di berkas mana pun.
2. **Given** berkas data disalin ke perangkat lain tanpa rahasia pemasangan, **When** berkas dibuka, **Then** pembacaan gagal dan tidak ada isi yang keluar.
3. **Given** kunci benar, **When** data dibaca, **Then** setiap catatan sama persis dengan aslinya.
4. **Given** kunci salah, **When** data dibaca, **Then** sistem mengembalikan galat. Sistem tidak mengembalikan data kosong atau data acak.
5. **Given** proses dimatikan saat menulis, **When** proses dibuka lagi, **Then** tidak ada catatan setengah jadi.

---

### User Story 2 - Dashboard membaca dan menulis lewat opg-core (Priority: P1)

Sebagai orang tua, saya ingin melihat laporan dan mengelola data di dashboard desktop. Dashboard harus memakai modul penyimpanan yang sama dengan perangkat anak.

**Why this priority**: Dashboard adalah satu-satunya tempat orang tua membaca dan mengelola data. Dua jalur penyimpanan akan membuat data berbeda.

**Independent Test**: Isi penyimpanan dengan data contoh. Jalankan dashboard. Bandingkan daftar dan angka laporan dengan data sumber. Ubah satu catatan dari dashboard dan baca ulang.

**Acceptance Scenarios**:

1. **Given** data tersimpan, **When** dashboard meminta laporan 30 hari, **Then** angka laporan sama dengan data sumber.
2. **Given** rentang tanggal dipilih, **When** laporan diminta, **Then** hanya catatan dalam rentang itu yang tampil.
3. **Given** tidak ada data, **When** laporan diminta, **Then** dashboard menampilkan laporan kosong tanpa galat.
4. **Given** dashboard menghapus satu catatan, **When** data dibaca lagi, **Then** catatan itu hilang dari penyimpanan.
5. **Given** dashboard menambah catatan, **When** dashboard membaca ulang penyimpanan, **Then** catatan baru terlihat.

---

### User Story 3 - Data lama dihapus otomatis (Priority: P2)

Sebagai orang tua, saya ingin data lama terhapus otomatis. Saya ingin mengatur masa simpan dan menghapus data sekarang bila perlu.

**Why this priority**: Data parental sangat pribadi. Retensi membatasi kerugian bila perangkat hilang atau disalahgunakan.

**Independent Test**: Isi penyimpanan dengan catatan lama dan baru. Jalankan pembersihan. Periksa catatan yang tersisa. Jalankan pembersihan sekali lagi dan bandingkan hasilnya.

**Acceptance Scenarios**:

1. **Given** catatan lebih tua dari masa retensi, **When** pembersihan berjalan, **Then** catatan itu terhapus.
2. **Given** catatan di dalam masa retensi, **When** pembersihan berjalan, **Then** catatan itu tetap ada.
3. **Given** pembersihan dijalankan dua kali, **When** selesai, **Then** hasil kedua sama dengan hasil pertama.
4. **Given** orang tua memilih hapus semua data, **When** aksi dijalankan, **Then** tidak ada catatan tersisa lewat API baca.
5. **Given** jam perangkat mundur, **When** pembersihan berjalan, **Then** catatan yang lebih baru tidak terhapus.

---

### User Story 4 - Ekspor dan impor manual (Priority: P3)

Sebagai orang tua, saya ingin mencadangkan data ke satu berkas terenkripsi dan memulihkannya. Saya tidak ingin bergantung pada server atau cloud.

**Why this priority**: Retensi menghapus data lama. Cadangan manual mencegah kehilangan permanen saat ganti perangkat.

**Independent Test**: Buat data contoh. Ekspor. Hapus semua data. Impor berkas yang sama. Bandingkan jumlah dan isi catatan.

**Acceptance Scenarios**:

1. **Given** data tersimpan, **When** orang tua memilih ekspor, **Then** satu berkas terenkripsi dibuat.
2. **Given** berkas ekspor dibuka tanpa kunci, **When** isinya dibaca, **Then** data tidak terbaca.
3. **Given** data sudah dihapus, **When** berkas ekspor diimpor, **Then** jumlah dan isi catatan sama dengan sebelum ekspor.
4. **Given** berkas ekspor rusak atau kuncinya salah, **When** diimpor, **Then** data yang ada tidak berubah.
5. **Given** berkas yang sama diimpor dua kali, **When** selesai, **Then** tidak ada catatan ganda.

---

### User Story 5 - Migrasi dari penyimpanan lama (Priority: P2)

Sebagai pemilik instalasi lama, saya ingin data dari berkas JSON dashboard dan cache aturan Android pindah ke penyimpanan baru. Saya tidak ingin kehilangan aturan atau riwayat.

**Why this priority**: Instalasi yang sudah berjalan punya data nyata. Migrasi yang gagal menghapus data pengguna.

**Independent Test**: Siapkan direktori data lama dengan contoh di setiap berkas. Jalankan migrasi. Bandingkan jumlah dan isi. Jalankan migrasi lagi.

**Acceptance Scenarios**:

1. **Given** berkas JSON dashboard dan cache aturan SharedPreferences berisi data, **When** migrasi berjalan, **Then** setiap catatan ada di penyimpanan baru.
2. **Given** migrasi dijalankan dua kali, **When** selesai, **Then** jumlah catatan tidak bertambah.
3. **Given** migrasi gagal di tengah, **When** proses dibuka lagi, **Then** berkas lama tetap utuh dan migrasi dapat diulang.
4. **Given** migrasi selesai, **When** aplikasi berjalan, **Then** aplikasi membaca aturan dari penyimpanan baru.
5. **Given** versi lama menulis berkas JSON lagi, **When** versi baru membuka aplikasi, **Then** catatan baru masuk tanpa menggandakan catatan lama.

### Edge Cases

- Disk penuh saat menulis catatan baru.
- Berkas data terpotong karena proses mati atau perangkat mati.
- Jam perangkat mundur atau maju mendadak.
- Dua proses membaca dan menulis pada waktu yang sama.
- Kunci hilang karena unpair atau reset aplikasi.
- Berkas impor berasal dari versi skema yang lebih baru.
- Ekspor berjalan saat penulisan baru masuk.
- Data historis tumbuh melebihi batas perangkat.
- Zona waktu perangkat berubah atau memakai waktu musim panas.
- Impor berisi catatan dengan ID yang sama tetapi isi berbeda.

## Requirements *(mandatory)*

### Functional Requirements

**Penyimpanan dan enkripsi**

- **FR-001**: `opg-core` HARUS memiliki satu modul penyimpanan (`storage`) yang dipakai Android dan desktop.
- **FR-002**: Modul HARUS menyimpan enam jenis data: peristiwa, laporan, riwayat lokasi, riwayat domain, peringatan kata kunci, dan kegagalan penegakan.
- **FR-003**: Modul HARUS mengenkripsi setiap catatan saat disimpan. Enkripsi HARUS terautentikasi.
- **FR-004**: Modul TIDAK BOLEH menulis isi catatan ke log, berkas sementara, atau pesan galat dalam bentuk teks asli.
- **FR-005**: Kunci data HARUS diturunkan dari rahasia pemasangan di perangkat.
- **FR-006**: Kunci data dan rahasia pemasangan TIDAK BOLEH dikirim ke perangkat lain, ditulis ke berkas ekspor, atau masuk log.
- **FR-007**: Modul HARUS menolak membaca data dengan kunci salah atau data rusak. Modul TIDAK BOLEH mengembalikan data sebagian.
- **FR-008**: Setiap penulisan HARUS atomik. Proses yang berhenti di tengah TIDAK BOLEH meninggalkan catatan sebagian.
- **FR-009**: Modul HARUS menyimpan waktu catatan dalam UTC. Android dan dashboard HARUS menampilkan waktu dalam zona waktu perangkat saat menampilkan data.
- **FR-010**: Modul HARUS menyimpan versi skema. Modul HARUS menolak membuka skema yang lebih baru dari versi aplikasi.

**Retensi dan penghapusan**

- **FR-011**: Modul HARUS menerapkan masa retensi yang dapat dikonfigurasi 1 sampai 90 hari. Bawaan: 30 hari, riwayat lokasi mentah 7 hari, dan peristiwa geofence 30 hari.
- **FR-012**: Modul HARUS menghapus catatan yang lebih tua dari masa retensi. Modul HARUS mempertahankan catatan di dalam masa retensi.
- **FR-013**: Pemrosesan retensi HARUS idempotent dan aman dijalankan berulang.
- **FR-014**: Modul HARUS menyediakan penghapusan manual per jenis data dan untuk semua data.
- **FR-015**: Modul HARUS mencatat jumlah catatan yang dihapus tanpa mencatat isinya.
- **FR-016**: Penghapusan TIDAK BOLEH membuat catatan terbaca lagi lewat API normal.

**Ekspor dan impor**

- **FR-017**: Modul HARUS mengekspor data ke satu berkas terenkripsi: JSONL berversi, terenkripsi XChaCha20-Poly1305, dengan kunci dari passphrase pengguna lewat Argon2id.
- **FR-018**: Modul HARUS mengimpor berkas ekspor yang dibuatnya.
- **FR-019**: Impor TIDAK BOLEH mengubah data yang ada saat berkas rusak, kunci salah, atau versi skema tidak didukung.
- **FR-020**: Impor HARUS idempotent. Impor dua kali dari berkas yang sama TIDAK BOLEH menggandakan catatan.
- **FR-021**: Ekspor dan impor TIDAK BOLEH memakai server atau jaringan.

**Dashboard**

- **FR-022**: Dashboard desktop HARUS memakai `opg-core` sebagai crate langsung untuk membaca dan menulis data.
- **FR-023**: Dashboard TIDAK BOLEH menyimpan sumber kebenaran kedua dalam berkas JSON setelah migrasi.
- **FR-024**: API baca HARUS mendukung daftar per jenis data dan rentang waktu dengan urutan yang stabil.
- **FR-025**: API tulis HARUS mendukung tambah, ubah, dan hapus catatan.

**Migrasi**

- **FR-026**: Migrasi HARUS memindahkan data dari berkas JSON dashboard: rules, blocked-domains, time-limits, weekly-usage, zones, geofence-events, comms, keywords, keyword-alerts, call-rules, capabilities, downtime, dan always-allowed.
- **FR-027**: Migrasi TIDAK memindahkan cache aturan Android dari SharedPreferences `rules_cache`. Cache dibuat ulang dari dashboard.
- **FR-028**: Migrasi HARUS mempertahankan setiap catatan. Jumlah dan isi sebelum dan sesudah HARUS sama.
- **FR-029**: Migrasi HARUS idempotent.
- **FR-030**: Migrasi yang gagal TIDAK BOLEH merusak atau menghapus berkas lama.
- **FR-031**: Penghapusan berkas lama HARUS menjadi langkah terpisah yang dapat dibatalkan.
- **FR-032**: Sistem HARUS menandai migrasi yang sudah selesai. Sistem TIDAK BOLEH mengimpor ulang catatan yang sudah ada.

**Ketahanan dan batas**

- **FR-033**: Penegakan TIDAK BOLEH berhenti karena penyimpanan gagal. Kegagalan HARUS dicatat tanpa isi sensitif.
- **FR-034**: Modul TIDAK BOLEH menyediakan cadangan cloud otomatis. Ekspor manual adalah satu-satunya jalur cadangan.
- **FR-035**: Modul TIDAK BOLEH menyimpan isi pesan, tangkapan layar, atau media. Modul hanya menyimpan metadata dan rujukan.

### Key Entities

- **Catatan**: Satu baris tersimpan. Punya jenis, waktu, dan muatan terenkripsi.
- **Peristiwa**: Kejadian dari perangkat anak, misalnya aplikasi dibuka atau aturan dicocokkan.
- **Laporan**: Ringkasan pemakaian harian atau mingguan untuk orang tua.
- **Riwayat Lokasi**: Titik lokasi dan waktu pencatatan.
- **Riwayat Domain**: Domain yang dibuka atau diblokir pada perangkat anak.
- **Peringatan Kata Kunci**: Kecocokan kata kunci tanpa isi pesan.
- **Kegagalan Penegakan**: Aksi penegakan yang gagal beserta alasannya.
- **Kunci Data**: Kunci turunan dari rahasia pemasangan. Tidak pernah keluar perangkat.
- **Berkas Ekspor**: Satu berkas terenkripsi berisi salinan data.
- **Penanda Migrasi**: Catatan versi skema dan status migrasi.

### Peta Migrasi Penyimpanan

| Sumber lama | Isi | Target | Catatan |
|---|---|---|---|
| `rules.json` | model aturan bersama | `opg-core::storage` | Sumber kebenaran dashboard saat ini. |
| `blocked-domains.json`, `time-limits.json`, `downtime.json`, `always-allowed.json`, `call-rules.json`, `capabilities.json` | daftar aturan | `opg-core::storage` | Gabungkan tanpa mengubah arti. |
| `weekly-usage.json` | laporan pemakaian | `opg-core::storage` | Data laporan lama. |
| `zones.json`, `geofence-events.json` | zona dan peristiwa geofence | `opg-core::storage` | Riwayat lokasi menyusul di M5. |
| `comms.json`, `keywords.json`, `keyword-alerts.json` | metadata komunikasi dan peringatan | `opg-core::storage` | Tanpa isi pesan. |
| Android SharedPreferences `rules_cache` | aturan terakhir dari dashboard | `opg-core::storage` | Cache dapat dibuat ulang. |
| Android SharedPreferences `pairing` | token dan kode rilis | tetap di `opg-core::pairing` | Bukan data penyimpanan. |

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Pemindaian semua berkas data dengan contoh teks unik menemukan 0 kecocokan teks asli.
- **SC-002**: 1.000 catatan ditulis lalu dibaca ulang menghasilkan 100% isi identik.
- **SC-003**: Pembacaan dengan kunci salah gagal 100% dan tidak mengembalikan isi.
- **SC-004**: Retensi menghapus 100% catatan yang lebih tua dari batas dan 0% catatan yang lebih baru.
- **SC-005**: Ekspor, hapus, lalu impor mengembalikan 100% jumlah dan isi catatan.
- **SC-006**: Impor berkas rusak mengubah 0 catatan.
- **SC-007**: Migrasi mempertahankan 100% catatan dari setiap berkas lama pada set uji.
- **SC-008**: Migrasi kedua menambah 0 catatan.
- **SC-009**: Pemindaian berkas ekspor, log, dan pesan galat menemukan 0 kunci atau rahasia pemasangan.
- **SC-010**: Dashboard membaca dan menulis 100% lewat `opg-core`. Tidak ada berkas JSON state baru setelah migrasi. Berkas ekspor manual tidak dihitung.
- **SC-011**: Modul membuka 0 koneksi jaringan selama uji.
- **SC-012**: Laporan 30 hari untuk 100.000 peristiwa selesai di bawah 2 detik pada perangkat kelas menengah.

## Assumptions

- M1 sudah menyediakan rahasia pemasangan yang stabil di `opg-core::pairing`.
- Dashboard desktop adalah aplikasi Tauri yang dapat memanggil `opg-core` langsung.
- Shim Android memanggil `opg-core` lewat UniFFI.
- Data lama berada di berkas JSON dashboard dan SharedPreferences Android yang sudah ada.
- Satu perangkat menyimpan data untuk satu profil keluarga.
- Tidak ada server developer dan tidak ada cadangan cloud.
- Jam perangkat cukup akurat. Selisih jam ditangani sebagai kasus tepi.
- Isi pesan, tangkapan layar, dan media tidak disimpan di modul ini.
- UI dashboard di luar cakupan. Spec ini menetapkan perilaku data, bukan tampilan.

## Keputusan

Diputuskan 2026-12-15. Fokus backend; UI menyusul.

| Pokok | Keputusan |
|---|---|
| Mesin penyimpanan | SQLite bundled + AEAD per catatan. Bukan SQLCipher. |
| Turunan kunci | HKDF-SHA256 dari rahasia pemasangan; salt tetap berversi; subkey per tujuan. |
| Pemilik data | Satu basis data per perangkat. Dashboard menerima catatan lewat sinkronisasi. |
| Retensi | Default 30 hari. Riwayat lokasi mentah 7 hari. Peristiwa geofence 30 hari. Dapat diubah 1-90 hari. |
| Ekspor | JSONL berversi, terenkripsi XChaCha20-Poly1305; kunci dari passphrase lewat Argon2id. |
| Impor | Gabung berdasarkan ID, lewati duplikat, laporkan konflik; tolak skema lebih baru. |
| Migrasi | Sekali saat start, idempoten, penanda skema; berkas lama diganti nama `*.migrated`. |
| Cache Android | Tidak dimigrasikan; dibuat ulang dari dashboard. |
| Lokasi berkas | Android `filesDir` privat, `allowBackup=false`; desktop direktori data aplikasi `0700`. |
| Konkurensi | Satu koneksi penulis di balik `Mutex`, WAL, transaksi. |
| Waktu | Simpan UTC; konversi di pemanggil atau UI. |
| Pairing ulang | Data lama tetap terenkripsi dan tidak terbaca tanpa kunci lama. Dashboard menawarkan ekspor lalu hapus. |
| Deteksi konten | Rilis pertama hanya pencocokan kata kunci di perangkat. ML ditunda sampai ada model, data uji, dan kajian privasi. |

Retensi hanya menghapus catatan. Retensi tidak menyentuh material pairing, kunci perangkat, atau status terpasang. Pairing ulang hanya terjadi setelah unpair, reset, atau ganti perangkat.

## Pertanyaan Terbuka

1. Batas ukuran basis data dan perilaku saat disk penuh.
2. Cakupan enkripsi metadata: kolom indeks (waktu, jenis) tetap plaintext atau ikut dienkripsi.
3. Migrasi `keyword_alerts` dan `usage_ledger` dari SharedPreferences.
4. Tampilan frontend dashboard.
