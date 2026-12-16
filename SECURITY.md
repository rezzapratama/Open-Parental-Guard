# Kebijakan Keamanan

Pagari Saja adalah aplikasi kontrol orang tua: ia memegang data yang sangat sensitif (lokasi anak, aktivitas, kredensial orang tua). Kami memperlakukan laporan celah keamanan dengan serius dan meminta pelaporan yang bertanggung jawab.

## Melaporkan celah (lakukan ini dulu — privat)

**Jangan membuka issue publik, pull request, atau diskusi publik untuk celah keamanan.** Pengungkapan publik sebelum ada perbaikan membahayakan keluarga yang memakai aplikasi ini.

Lapor secara privat lewat salah satu:

1. **GitHub Private Vulnerability Reporting** (disarankan): buka tab **Security → Report a vulnerability** di repo ini.
2. Bila tidak tersedia: buka issue singkat **tanpa detail celah** untuk meminta kontak privat.

Sertakan, sebisanya:

- Deskripsi celah dan dampaknya.
- Langkah reproduksi atau proof-of-concept.
- Versi/commit, OS, dan perangkat yang terpengaruh.
- Usulan perbaikan bila ada.

## Yang bisa kamu harapkan

- **Konfirmasi penerimaan** dalam ~72 jam.
- **Penilaian awal** (valid/tidak, tingkat keparahan) dalam ~7 hari.
- Kami bekerja sama menetapkan jadwal perbaikan, dan memberi kredit kepada pelapor bila diinginkan.
- **Pengungkapan terkoordinasi:** detail dipublikasikan setelah perbaikan tersedia, dengan target hingga 90 hari. Kami akan mengabari bila butuh lebih lama.

## Lingkup (threat model)

Karena ini aplikasi parental control, laporan yang paling kami hargai:

- **Bypass oleh anak** yang mudah/tidak seharusnya: mematikan proteksi, mencopot, menonaktifkan layanan, atau melewati pembatasan tanpa PIN/izin orang tua.
- **Kelemahan penyimpanan kredensial/PIN** (PIN lemah, token tak kedaluwarsa tanpa kontrol, rahasia tersimpan tak terenkripsi).
- **Kebocoran data** sensitif atau **telemetri diam-diam** ke pihak ketiga.
- **Kelemahan kripto / E2E**: pairing yang bisa di-MITM, replay, kunci bocor dari perangkat, downgrade.
- **Tertanamnya kunci rahasia** (FCM/APNs/service account/auth key) di dalam aplikasi atau repo.

Di luar lingkup (umumnya): serangan yang butuh akses fisik penuh + root/unlock perangkat anak, atau kompromi OS itu sendiri — sebutkan saja bila relevan, kami nilai per kasus.

## Prinsip keamanan kami

- Kodenya **open source**, jadi keamanan **tidak** boleh bergantung pada kerahasiaan kode. Fokus proteksi: konfigurasi/PIN, integritas proses/layanan sesuai kemampuan OS, dan transparansi data.
- **Local-first & E2E**: data tinggal di perangkat pengguna; kunci dibuat saat pairing dan tidak pernah keluar dari perangkat.
- **Tanpa server developer**, jadi tidak ada basis data terpusat untuk dibobol.

## Advisory dependensi yang diketahui

Kami memantau advisory RustSec dan Dependabot. Status per 2026-12-17:

- **`curve25519-dalek` 4.1.3 (RUSTSEC-2026-0620).** Bug aritmetika backend AVX-512. Untuk versi 4.x, bug hanya aktif pada build Rust nightly di CPU x86_64 dengan AVX-512. Build rilis kami memakai Rust stable dan target arm64, jadi backend rentan tidak dipilih. Perbaikan penuh menunggu `spake2` 0.5 stabil.
- **`rustls` 0.21 / `rustls-webpki` 0.101 di dashboard (lewat `tiny_http` vendored).** Beberapa advisory TLS. Sertifikat dashboard tetap di-pin saat pairing. Upgrade menunggu penggantian `tiny_http`.
- **Crate unmaintained** seperti `bincode`, `paste`, `basic-toml`, `chrono`, dan beberapa crate `zbus` di dashboard. Tidak ada upgrade tersedia; risikonya dicatat.

Kami meninjau bagian ini saat `spake2` 0.5 stabil atau `tiny_http` diganti.

## Versi yang didukung

Proyek masih pra-rilis. Selama tahap ini, hanya perkembangan terbaru di `main` yang menerima perbaikan keamanan. Kebijakan dukungan versi akan diperjelas pada rilis bertanda (tag) pertama.
