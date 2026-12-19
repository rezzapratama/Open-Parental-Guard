# Product

<!-- impeccable:product-schema 1 -->

## Platform

adaptive

## Users

Orang tua yang mengawasi dan membatasi perangkat anak, serta anak yang memakai perangkat terpantau. Antarmuka utama berbahasa Indonesia.

## Product Purpose

Pagari Saja adalah kontrol orang tua gratis dan open source. Produk ini memantau dan membatasi perangkat anak tanpa langganan dan tanpa server milik developer. Keberhasilan berarti anak tetap aman dan orang tua tidak membayar langganan.

## Positioning

Satu-satunya kontrol orang tua yang tidak bergantung pada server developer. Perangkat terhubung langsung lewat LAN atau P2P terenkripsi, data tetap local-first, dan kunci E2E tidak pernah keluar dari perangkat. Aplikasi berbasis cloud tidak dapat mengklaim ini dengan jujur.

## Operating Context

- Orang tua memasangkan perangkat anak lewat kode 6 digit (SPAKE2).
- Orang tua menetapkan kebijakan, memantau lokasi/geofence/SOS, filter web, dan ringkasan notifikasi.
- Anak membawa perangkat terpantau; agen Android memakai Accessibility, UsageStats, VPN, dan DeviceOwner.
- Dashboard orang tua berjalan di desktop (Tauri). CLI dipakai untuk diagnosa.
- Transport saat ini LAN-only; jalur WAN dan Tailscale opsional menyusul.

## Capabilities and Constraints

- Inti Rust bersama: `opg-core` (kripto E2E, pairing, policy, storage) dan `opg-net` (transport LAN/RP0, framing).
- Android memakai UniFFI dengan shim native tipis; desktop dan CLI menaut crate Rust langsung.
- Agen iOS awal ada: pairing, tarik aturan, evaluasi lokal. Penegakan menunggu entitlement Family Controls.
- Keterbatasan: iOS paling terbatas karena aturan Apple; Android 12+ memaksa indikator privasi kamera/mik; transport WAN belum ada.
- Status pra-rilis. Inti Rust stabil dan teruji. Aplikasi penuh masih eksperimental.
- Istilah baku: Pagari Saja, RP0 (tanpa server), local-first, E2E, pairing, opg-core, opg-net.

## Brand Commitments

- Nama: Pagari Saja.
- Lisensi: MPL-2.0.
- Bahasa antarmuka: Indonesia.
- Aset merek ada di `assets/brand/pagari-saja/`; panduan di `docs/brand/pagari-saja/`.

## Evidence on Hand

- `README.md` menjelaskan tujuan, arsitektur, status, dan keterbatasan.
- `docs/`: `decisions.md`, `platform-notes.md`, `device-owner.md`, `filter-import.md`, panduan merek, dan tinjauan arsitektur.
- `specs/`: kontrak fitur per modul (contoh: `011-child-safety-controls`, `004-location-geofence-sos`, `002-m2-policy-engine`).
- Kode inti di `code/opg-core/`, `code/opg-net/`, `code/opg-cli/`, `code/android-agent/`, `code/ios-agent/`, `code/desktop-dashboard/`.
- Belum ada testimoni, studi kasus, harga, atau benchmark publik. Jangan mengarang.

## Product Principles

1. Gratis tanpa server developer: tidak ada langganan dan tidak ada biaya server.
2. Local-first dan E2E: kunci dan data tetap di perangkat pengguna.
3. Terbuka untuk diaudit: keamanan bertumpu pada desain, bukan kerahasiaan kode.
4. Inti sekali, shim tipis: logika sensitif hidup di Rust bersama.
5. Transparan ke anak: pemantauan yang dapat diketahui, bukan penyusupan diam-diam.

## Accessibility & Inclusion

WCAG 2.2 AA.
