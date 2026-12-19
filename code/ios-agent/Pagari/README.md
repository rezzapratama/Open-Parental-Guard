# Pagari iOS agent (B1 + B2)

Pairing ke dashboard, token di Keychain, tarik aturan, kirim status, dan
evaluasi kebijakan lokal lewat inti Rust `opg-core`. Belum ada penegakan: iOS
tidak mengizinkan pemblokiran aplikasi lain tanpa entitlement Family Controls
dari Apple.

## Struktur

- `Sources/Pagari`: UI SwiftUI dan klien dashboard.
- `Sources/PagariKit`: format wire dan parsing murni Foundation.
- `Sources/PolicyCore`: binding Swift hasil generate plus `PolicyBridge`.
- `Sources/opg_coreFFI`: header dan modulemap inti Rust.
- `lib/libopg_core.a`: arsip untuk target aktif; tidak dikomit.

## Siapkan inti

```bash
cd ios-agent
./scripts/build-core.sh      # bangun macOS + iOS, generate binding Swift
```

Arsip statis masuk ke `../opg-core/target/...`. Pilih yang cocok sebelum build:

```bash
./scripts/select-core.sh macos       # untuk swift test
./scripts/select-core.sh simulator   # untuk simulator iOS
./scripts/select-core.sh device      # untuk iPhone
```

## Bangun dan uji

```bash
cd ios-agent/Pagari
./build.sh test              # 12 uji Swift di macOS (PagariKit + PolicyCore)
./build.sh simulator         # build aplikasi simulator
./build.sh device            # build aplikasi perangkat
```

Jalankan di simulator:

```bash
OPG_CORE_LIB="$PWD/lib" xtool dev run --simulator
```

Pasang ke iPhone:

```bash
OPG_CORE_LIB="$PWD/lib" xtool dev run --usb
```

Apple ID gratis membatasi jumlah sertifikat. xtool mungkin meminta pencabutan
sertifikat lama; itu tindakan di akun Anda, jadi putuskan sendiri saat diminta.

## Alur

1. Masukkan alamat dashboard, port (bawaan 48219), kode pairing, dan nama
   perangkat.
2. Sertifikat dashboard dipin saat pairing pertama (TOFU) dan disimpan di
   Keychain. Koneksi berikutnya menolak sertifikat lain.
3. Token disimpan di Keychain. Aturan ditarik dari `GET /rules?token=...`.
4. JSON aturan dimuat ke `PolicyEngine`. Layar bisa memeriksa domain terhadap
   aturan yang sama dengan Android dan dashboard.
5. Status minimum dikirim ke `POST /status` dengan tier `none`.
