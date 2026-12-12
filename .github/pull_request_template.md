<!-- Terima kasih atas kontribusimu! Isi bagian di bawah dan hapus baris komentar ini. -->

## Ringkasan

<!-- Apa yang diubah PR ini, dan kenapa? -->

## Issue terkait

<!-- mis. Closes #123 -->

## Jenis perubahan

- [ ] Perbaikan bug
- [ ] Fitur baru
- [ ] Dokumentasi
- [ ] Refactor / perawatan
- [ ] Lainnya:

## Platform terdampak

- [ ] Android
- [ ] iOS
- [ ] Desktop (Windows/macOS/Linux)
- [ ] Inti Rust (opg-core / opg-net)

## Cara uji

<!-- Langkah untuk memverifikasi. Sebut perangkat/emulator/OS bila fitur menyentuh izin sistem. -->

## Dampak ke Matriks Kesetaraan Fitur

<!-- Apakah PR ini mengubah status fitur di suatu platform (Selesai/Proses/Terbatas/Tidak mungkin)? Jika ya, jelaskan. Jika tidak, tulis "tidak ada". -->

## Daftar periksa

- [ ] `cargo fmt --check`, `cargo clippy -D warnings`, dan `cargo test` lulus untuk crate yang kusentuh (bila menyentuh Rust).
- [ ] Logika/kripto baru punya test, termasuk kasus gagal.
- [ ] Tidak menanam kunci rahasia (FCM/APNs/service account/auth key).
- [ ] Tidak menambah ketergantungan pada server developer / cloud berbayar.
- [ ] String UI lewat i18n, bukan di-hardcode.
- [ ] Dokumentasi diperbarui bila perlu.
