# Research: Filter Web dan Riwayat Domain

Tanggal: 2026-12-16. Keputusan didasarkan pada kode di cabang ini.

## R1. Lingkup VpnService: filter DNS, bukan relay penuh

**Keputusan**: TUN hanya menangkap lalu lintas DNS. Layanan menambahkan alamat DNS
virtual sebagai `addDnsServer`, lalu `addRoute` hanya untuk alamat itu (bukan
`0.0.0.0/0`). Semua kueri DNS dari aplikasi masuk ke TUN, diparse, lalu diteruskan ke
resolver upstream lewat `DatagramSocket` yang di-`protect`.

**Alasan**: Tanpa default route, tidak ada paket TCP/UDP lain yang masuk TUN, jadi tidak
perlu relay paket atau reassembly TLS. Ini menutup P1 (blokir domain dan subdomain untuk
aplikasi yang memakai resolver sistem), hemat baterai, dan kecil untuk diuji.

**Batas yang didokumentasikan**: aplikasi dengan DNS-over-HTTPS, QUIC, resolver IP
hardcoded, atau alamat IP literal melewati filter. Spec sudah menyebutnya (edge case,
FR-006, FR-014). Mitigasi SNI menunggu milestone yang membutuhkan relay penuh.

**Alternatif ditolak**:
- Relay TCP penuh + parsing SNI: ratusan baris reassembly, buffer per koneksi, dan uji
  jaringan yang rumit. Bukan P1.
- MITM sertifikat: melanggar FR-006 dan prinsip privasi.

## R2. Parsing DNS di inti

**Keputusan**: `opg-core::webfilter::dns` menyediakan:
- `parse_question(packet) -> Option<DnsQuestion>` dengan nama Ternormalisasi dan tipe.
- `nxdomain(packet) -> Option<Vec<u8>>` yang menyalin ID, menyalin bagian pertanyaan,
  dan menetapkan RCODE 3 tanpa jawaban.
- `passthrough(packet) -> bool` bila paket tidak dapat diparse.

**Alasan**: Murni byte, mudah diuji dengan paket contoh, dan tidak butuh dependensi baru.
Penanganan pointer kompresi di bagian pertanyaan jarang tetapi mudah: ikuti satu kali.

**Alternatif ditolak**: library DNS baru. Menambah dependensi untuk satu fungsi kecil.

## R3. Normalisasi dan pencocokan domain

**Keputusan**: `normalize_domain` memangkas spasi dan titik akhir, membuang skema dan
path bila ada, lalu huruf kecil. Pencocokan memakai `policy::matcher::check_domain`
yang sudah menangani subdomain dan batas titik. Domain non-ASCII dibiarkan apa adanya
untuk riwayat, tetapi tidak diblokir karena daftar blokir disimpan ASCII.

**Alasan**: Satu aturan pencocokan untuk kebijakan dan filter; tidak ada duplikasi.

**Alternatif ditolak**: implementasi suffix-cocok sendiri di `webfilter`.

## R4. Riwayat: agregat di ponsel, record di dashboard

**Keputusan**: Ponsel menyimpan peta `domain -> {count, last_ms}` di SharedPreferences
JSON (maksimal 500 domain, yang terlama dibuang). Setiap push status mengirim
`domain_visits`, dan antrean dibersihkan setelah dashboard menjawab 200. Dashboard menulis
`RecordKind::Domain` dengan payload `{token, domain, count, time}` lalu memangkas record
kedaluwarsa (retensi 30 hari bawaan).

**Alasan**: Sama dengan pola lokasi dan SOS M5; dedupe dan retensi memakai penyimpanan
terenkripsi yang sudah ada. Ponsel tidak menyimpan riwayat panjang, hanya antrean.

**Alternatif ditolak**: menyimpan seluruh riwayat di ponsel. Menduplikasi data sensitif.

## R5. Kapabilitas

**Keputusan**: Tambah `web` dan `web_history` ke ketiga tipe `Capabilities`
(`opg-core::policy::model`, `desktop-dashboard::sync`, dan Kotlin `SyncProtocol`).
Keduanya bawaan `false`. `web_history` hanya berlaku bila `web` menyala.

**Alasan**: Mengikuti pola `location`/`comms`/`keywords`; `drop_unconsented` di dashboard
otomatis membuang `domain_visits` bila `web` mati, dan `web_status` tetap dilaporkan.
Kapabilitas eksplisit memenuhi konstitusi.

**Alternatif ditolak**: satu flag `web` untuk keduanya. FR-010 mewajibkan riwayat bisa
mati tanpa mematikan blokir.

## R6. Persetujuan VPN dan siklus layanan

**Keputusan**:
- `MainActivity` menambah tombol "Turn on web filter": panggil `VpnService.prepare(this)`.
  Bila hasilnya Intent, buka dialog sistem dengan `startActivityForResult`; bila null,
  persetujuan sudah ada.
- Setelah disetujui, mulai `WebFilterService` sebagai layanan biasa (VpnService adalah
  pengecualian batas latar Android).
- `SyncClient` memulai layanan yang sama saat `web` menyala dan persetujuan ada, dan
  menghentikannya saat `web` mati. Receiver `BOOT_COMPLETED` yang sudah ada memulihkan
  filter setelah reboot (FR-012).
- Indikator VPN bawaan Android (ikon kunci) selalu tampil selama TUN aktif; itu indikator
  OS yang diwajibkan. Layanan tidak memanggil `startForeground` tambahan.

**Alasan**: Hanya Activity yang boleh menampilkan dialog consent. Layanan tetap dapat
dipulihkan tanpa membuka aplikasi.

**Alternatif ditolak**: meminta consent dari layanan. Android melarangnya.

## R7. Status filter ke dashboard

**Keputusan**: `WebFilterState` (object Kotlin) menyimpan status: `active`,
`consent_revoked`, `paused_other_vpn`, `off`. `SyncClient` mengirim `web_status` di
`/status`; dashboard menampilkannya di kartu perangkat. Status dihitung dari hasil
`VpnService.prepare`, penanda TUN aktif, dan exception saat `establish`.

**Alasan**: FR-011. Tanpa status, orang tua mengira filter berjalan.

## R8. Tampilan dan penghapusan riwayat

**Keputusan**: Dashboard menambah bagian "Web history" dengan daftar per domain
(waktu, perangkat, hitungan) dan tombol hapus per perangkat. Perintah Tauri:
`list_domain_history` dan `clear_domain_history(token)`. `forget_device_logs` juga
menghapus record domain milik token yang di-unpair (FR-016).

**Alasan**: UI daftar yang ada sudah punya pola hapus serupa (keyword alerts, geofence).
Storage sudah menyediakan `delete(id)`.

## R9. Uji

**Keputusan**:
- `opg-core`: uji parser DNS (paket valid, nama terkompresi, paket rusak), NXDOMAIN
  mempertahankan ID dan pertanyaan, normalisasi, pencocokan subdomain dan false positive,
  agregasi 500 domain.
- Dashboard: `/status` dengan `domain_visits` menulis record domain sekali per agregat,
  `web_status` tampil, hapus per token, unpair membersihkan.
- Android JVM: parse kapabilitas baru, body status memuat `domain_visits` dan
  `web_status` hanya bila relevan, antrean agregat bolak-balik JSON.
- Manual: emulator, `ping -c1 example.com` gagal untuk domain terblokir dan berhasil untuk
  domain lain; riwayat tampil; cabut consent VPN.
