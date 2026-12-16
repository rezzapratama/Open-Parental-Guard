# Pagari iOS agent (B1)

Pairing ke dashboard, simpan token di Keychain, tarik aturan, dan kirim status.
Belum ada penegakan: iOS tidak mengizinkan pemblokiran aplikasi lain tanpa
entitlement Family Controls dari Apple.

## Bangun dan uji

```bash
cd ios-agent/Pagari
swift test                                   # logika murni di macOS
xtool dev build                              # perangkat iOS
xtool dev build --triple arm64-apple-ios-simulator
```

## Jalankan

- Simulator: `xtool dev run --simulator`, atau pasang manual dengan `simctl`.
- iPhone: `xtool dev run --usb`. Apple ID gratis membatasi jumlah sertifikat;
  xtool mungkin meminta pencabutan sertifikat lama. Itu tindakan di akun Anda,
  jadi putuskan sendiri saat diminta.

## Alur

1. Masukkan alamat dashboard, port (bawaan 48219), kode pairing, dan nama
   perangkat.
2. Sertifikat dashboard dipin saat pairing pertama (TOFU). Pin disimpan di
   Keychain; koneksi berikutnya menolak sertifikat lain.
3. Token disimpan di Keychain. Aturan ditarik dari `GET /rules?token=...` dan
   diringkas di layar.
4. Status minimum dikirim ke `POST /status` dengan tier `none`.
