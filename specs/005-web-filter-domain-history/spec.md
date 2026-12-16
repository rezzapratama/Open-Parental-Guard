# Feature Specification: Filter Web dan Riwayat Domain

**Feature Branch**: `005-web-filter-domain-history`

**Created**: 2026-12-16

**Status**: Implemented; validasi perangkat tertunda

**Input**: User description: "M6: filter web lokal lewat VpnService tanpa root plus riwayat domain, mengikuti rencana fitur Pagari Saja."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Domain terlarang diblokir (Priority: P1)

Orang tua menambahkan domain ke daftar blokir di dashboard. Setelah kapabilitas web dinyalakan dan persetujuan VPN sistem diberikan sekali di ponsel anak, browser di ponsel anak tidak dapat membuka domain itu. Domain lain tetap terbuka normal.

**Why this priority**: Pemblokiran adalah nilai inti; riwayat hanya pelengkap.

**Independent Test**: Tambahkan `example.com` ke daftar blokir, buka `https://example.com` di browser emulator, dan pastikan gagal dimuat. Buka `https://example.org` dan pastikan berhasil.

**Acceptance Scenarios**:

1. **Given** kapabilitas web mati, **When** orang tua menambahkan domain, **Then** tidak ada lalu lintas yang difilter dan dashboard menyatakan filter belum aktif.
2. **Given** kapabilitas web menyala dan persetujuan VPN belum diberikan, **When** ponsel anak membuka aplikasi, **Then** dialog VPN sistem muncul sekali dan tidak ada lalu lintas difilter sebelum disetujui.
3. **Given** VPN aktif dan `example.com` diblokir, **When** anak membuka `https://example.com` atau `https://www.example.com`, **Then** koneksi ditolak.
4. **Given** VPN aktif dan `example.com` diblokir, **When** anak membuka `https://notexample.com` atau `https://example.com.evil.net`, **Then** keduanya tetap terbuka.
5. **Given** daftar blokir berubah di dashboard, **When** ponsel berikutnya menyegarkan aturan, **Then** domain baru langsung diblokir tanpa restart aplikasi.

---

### User Story 2 - Orang tua melihat riwayat domain (Priority: P2)

Orang tua menyalakan riwayat domain. Dashboard menampilkan domain yang dikunjungi perangkat anak beserta waktu dan jumlah kunjungan. Riwayat hanya berisi nama domain, tanpa path, query, isi halaman, atau judul.

**Why this priority**: Riwayat membuat filter dapat diaudit dan membantu orang tua menyesuaikan daftar blokir.

**Independent Test**: Buka tiga domain berbeda di ponsel anak, tunggu satu siklus sinkronisasi, dan pastikan ketiganya tampil di dashboard dengan waktu dan hitungan benar.

**Acceptance Scenarios**:

1. **Given** riwayat mati, **When** anak membuka domain apa pun, **Then** tidak ada record domain baru yang tersimpan.
2. **Given** riwayat menyala, **When** anak membuka `https://contoh.com/a?b=1`, **Then** dashboard hanya menampilkan `contoh.com` dengan satu hitungan.
3. **Given** domain yang sama dibuka tiga kali dalam satu menit, **When** tersinkron, **Then** dashboard menampilkan waktu terakhir dan hitungan tiga, bukan tiga baris.
4. **Given** riwayat berisi entri, **When** orang tua menekan hapus, **Then** entri hilang dari dashboard dan dari penyimpanan terenkripsi.
5. **Given** riwayat menyala tetapi kapabilitas web dimatikan, **When** anak membuka domain, **Then** tidak ada record baru.

---

### User Story 3 - Status filter terlihat dan dapat dipulihkan (Priority: P3)

Dashboard menunjukkan apakah filter aktif, dijeda karena VPN lain, atau dicabut. Bila persetujuan VPN dicabut di ponsel, dashboard menyatakannya dan orang tua dapat mengaktifkan ulang dari aplikasi anak.

**Why this priority**: Tanpa status, orang tua mengira filter berjalan padahal tidak.

**Independent Test**: Cabut persetujuan VPN lewat setelan Android, kirim status berikutnya, dan pastikan dashboard menampilkan "tidak aktif". Aktifkan ulang dan pastikan pulih.

**Acceptance Scenarios**:

1. **Given** VPN aktif, **When** status berikutnya terkirim, **Then** dashboard menampilkan "filter aktif".
2. **Given** persetujuan VPN dicabut, **When** status berikutnya terkirim, **Then** dashboard menampilkan "persetujuan dicabut" dan tidak mengklaim filter berjalan.
3. **Given** VPN lain aktif sehingga filter tidak bisa jalan, **When** status terkirim, **Then** dashboard menampilkan "dijeda VPN lain".
4. **Given** anak memulai ulang ponsel, **When** sistem menyalakan ulang layanan, **Then** filter aktif kembali tanpa membuka aplikasi bila persetujuan masih ada.

### Edge Cases

- Koneksi memakai alamat IP langsung tanpa nama domain: tidak ada domain yang bisa dicocokkan atau dicatat; koneksi dibiarkan.
- Aplikasi memakai DNS-over-HTTPS atau QUIC: filter hanya bekerja sejauh nama domain terlihat tanpa root; dashboard menyatakan batas ini, bukan mengklaim semua lalu lintas terblokir.
- Portal captive (Wi-Fi bandara/hotel): jangan blokir halaman login portal; hanya daftar blokir yang berlaku.
- VPN lain aktif sebelum filter dinyalakan: Android hanya mengizinkan satu VPN; filter menunggu dan melaporkan status.
- Opsi "Always-on VPN" atau lockdown Android: bila pengguna menyalakannya untuk Pagari Saja, lalu lintas tanpa filter tidak bocor; bila dibatalkan, aplikasi tetap berjalan.
- Ponsel mati mendadak: riwayat yang belum tersinkron hilang paling banyak satu siklus; tidak ada data mentah yang bocor.
- Domain dibuka lewat profil kerja atau pengguna lain di perangkat: hanya pengguna yang memasang aplikasi yang difilter.
- Zona waktu perangkat salah: waktu record adalah waktu UTC perangkat dan dashboard menandai waktu yang mustahil.
- Domain internasional (IDN) atau huruf besar: pencocokan tidak peka huruf besar dan memakai bentuk ASCII/punycode.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Sistem HARUS hanya mengaktifkan filter web setelah kapabilitas web dinyalakan orang tua dan persetujuan VPN sistem diberikan di ponsel anak. Kapabilitas bawaan mati.
- **FR-002**: Sistem HARUS menampilkan notifikasi layanan depan selama VPN aktif, sesuai kewajiban Android.
- **FR-003**: Sistem HARUS menolak koneksi ke domain pada daftar blokir, termasuk subdomainnya, tanpa membedakan huruf besar-kecil.
- **FR-004**: Sistem TIDAK BOLEH memblokir domain yang hanya mirip, misalnya `notexample.com` atau `example.com.evil.net` saat `example.com` diblokir.
- **FR-005**: Sistem HARUS menerapkan daftar blokir terbaru tanpa restart aplikasi setelah aturan tersinkron.
- **FR-006**: Sistem TIDAK BOLEH membongkar isi lalu lintas, memasang sertifikat MITM, atau menyimpan isi halaman. Filter bekerja pada nama domain yang terlihat tanpa root (DNS dan SNI).
- **FR-007**: Sistem HARUS mencatat kunjungan domain hanya bila riwayat dinyalakan eksplisit. Record hanya berisi nama domain, token perangkat, waktu, dan hitungan. Tanpa path, query, judul, atau isi.
- **FR-008**: Sistem HARUS menyimpan record domain di penyimpanan terenkripsi M3 dengan retensi bawaan 30 hari.
- **FR-009**: Dashboard HARUS menampilkan riwayat domain per perangkat, urut terbaru, dan menyediakan hapus per entri atau seluruh perangkat.
- **FR-010**: Mematikan riwayat HARUS berhenti membuat record baru tanpa mematikan pemblokiran.
- **FR-011**: Sistem HARUS melaporkan status filter ke dashboard: aktif, persetujuan dicabut, dijeda VPN lain, atau mati.
- **FR-012**: Sistem HARUS memulihkan filter setelah reboot bila persetujuan VPN masih ada, tanpa membuka aplikasi.
- **FR-013**: Sistem TIDAK BOLEH mengirim domain atau riwayat ke selain dashboard yang dipasangkan.
- **FR-014**: Sistem HARUS menangani koneksi tanpa nama domain, DNS-over-HTTPS, QUIC, dan portal captive tanpa crash dan tanpa memblokir portal captive.
- **FR-015**: Memanfaatkan ulang daftar blokir domain M2 yang sudah ada; penambahan dan penghapusan domain lewat UI dashboard saat ini.
- **FR-016**: Unpair atau penghapusan perangkat HARUS menghapus riwayat domain perangkat itu dari dashboard.

### Key Entities

- **WebVisit**: nama domain ternormalisasi, token perangkat, waktu terakhir, hitungan, id record.
- **WebFilterStatus**: aktif atau tidak, alasan (persetujuan dicabut, VPN lain, mati), waktu laporan.
- **BlockedDomain**: entri daftar blokir dari aturan keluarga (sudah ada di M2).
- **WebHistorySetting**: riwayat menyala atau mati; bagian dari aturan yang dikirim ke ponsel.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Domain yang diblokir gagal dimuat dalam 5 detik setelah percobaan; domain lain berhasil dimuat normal.
- **SC-002**: Kunjungan baru tampil di dashboard dalam 30 detik setelah sampel diterima di jaringan lokal.
- **SC-003**: Ekspor penyimpanan tidak pernah memuat path, query, judul, atau isi halaman dari kunjungan.
- **SC-004**: Dengan filter aktif, konsumsi baterai tambahan di bawah 5 persen per jam pada perangkat uji menengah.
- **SC-005**: Dengan riwayat mati, jumlah record domain tidak bertambah setelah 24 jam, sementara pemblokiran tetap bekerja.
- **SC-006**: Tidak ada pemblokiran salah pada 20 domain uji yang mirip dengan entri daftar blokir.

## Assumptions

- Dashboard dan ponsel sudah dipasangkan; transport dan aturan keluarga sudah ada dari M0-M3.
- Penyimpanan terenkripsi dan retensi sudah ada dari M3.
- Penyimpanan record domain memakai jenis record `domain` yang sudah didefinisikan.
- VpnService adalah satu-satunya mekanisme tanpa root; perangkat dengan root tidak menjadi target M6.
- Orang tua yang menilai keputusan blokir; tidak ada klasifikasi konten otomatis di M6.

## Dependencies

- M0-M3 selesai dan digabung.
- Android `VpnService`, izin `BIND_VPN_SERVICE`, dan persetujuan pengguna sekali.
- Daftar blokir domain dan UI dashboard dari M2.
- Tipe record `domain` dan retensi dari M3.
