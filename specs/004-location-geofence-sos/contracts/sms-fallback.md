# Contract: Cadangan SMS SOS

Dipakai oleh `SosSender` di ponsel anak ketika push data tidak berhasil.

## Prasyarat

- `SEND_SMS` diberikan (permintaan runtime saat tombol SOS pertama ditekan).
- `emergency_contact` dari `/rules` tidak kosong dan lolos validasi (minimal 6 digit).
- Izin lokasi tidak wajib. Tanpa fix, SMS tetap dikirim tanpa lokasi.

## Isi pesan

```text
SOS dari <nama perangkat> pukul <HH:MM>. Buka Pagari Saja.
```

- `<nama perangkat>` dari pairing, maksimal 32 karakter.
- `<HH:MM>` waktu lokal perangkat.
- Tidak ada koordinat, alamat, tautan, isi pesan, atau nama aplikasi.
- Satu SMS per SOS, dipotong aman ke batas 70 karakter GSM-7. Bila lebih, potong nama
  perangkat, bukan penanda SOS.

## Status

- `SmsManager.sendTextMessage` sukses -> `SosAlert.status = Sent`, `channel = Sms`.
- Exception atau hasil error -> `Failed`, tetap di antrean, dicoba lagi pada siklus berikut.
- `SosLimiter` 60 detik mencegah banjir SMS.

## Uji

- `opg-core::location::sos::sms_text` menghasilkan teks tanpa koordinat dan tidak melebihi
  batas panjang.
- Android JVM: antrean SOS gagal dipertahankan; SOS ganda dalam 60 detik diabaikan.
- Dashboard: alert SOS dengan lokasi opsional tampil; alert tanpa lokasi tetap tampil.
