# Desain: Rebuild Open Parental Guard di sekitar Inti Rust Bersama

**Tanggal:** 2026-12-12 · **Status:** menunggu approve owner · **Penulis:** Claude (arsitek)

---

## 1. Tujuan & alasan

Bangun aplikasi parental control gratis (tanpa server/langganan) setara AirDroid
Parental Control, lintas platform, UI utama bahasa Indonesia. MVP lama sudah jalan
(Android Kotlin + dashboard Tauri, LAN-only) tapi arsitekturnya belum siap untuk:
lintas platform penuh, jaringan serverless jarak jauh (RP0), E2E, dan banyak fitur
parity. **Alasan rebuild:** taruh semua logika yang tak bergantung OS di satu
**inti Rust bersama**, supaya logika ditulis & diuji sekali, dipakai semua platform,
dan mudah dirawat bertahun-tahun. Shim native tinggal tipis.

## 2. Sasaran / Non-sasaran / Anti-sasaran

**Sasaran**
- Satu inti Rust: jaringan RP0, crypto E2E, sync, mesin kebijakan, storage.
- Shim native tipis: Kotlin (API sistem Android), Swift (iOS nanti), Tauri (dashboard).
- Local-first: data hanya di perangkat user. Antar-perangkat E2E.
- Transparan: selalu ada notifikasi + indikator jujur saat memantau.
- Pairing disetujui di perangkat anak (kode/QR). Kunci lahir saat pairing, tak keluar perangkat.

**Non-sasaran (sekarang)**
- iOS implementasi penuh (desain dulu; batas Family Controls didokumentasikan).
- Fitur throughput tinggi jarak jauh lewat Tor (dilarang; snapshot saja).
- Family chat, deteksi gambar ML (modul opsional, belakangan).

**Anti-sasaran (jangan pernah)**
- Mode tersembunyi, ikon disamarkan, rekam kamera/mic/layar tanpa indikator → **dibuang permanen** (stalkerware, dilarang Play, lawan prinsip, Android 12+ paksa indikator).
- Menanam kunci rahasia (APNs/FCM/service account/auth key) di aplikasi.
- Server milik developer / VPS / cloud berbayar bersama.
- Intersep **isi** SMS/panggilan/kontak (AirDroid sendiri tak melakukannya; metadata saja).

## 3. Batasan

- **Biaya:** hanya akun Apple Developer, akun Google Play, kuota internet user.
- **RP0:** tanpa server developer. Jalur: LAN → P2P (WebRTC+STUN publik, signaling Nostr) → relay keluarga → Tor (data kecil) → offline mailbox. Tailscale opsional.
- **E2E:** semua komunikasi terenkripsi; kunci dibuat saat pairing, tak pernah keluar perangkat.
- **Local-first:** buffer terenkripsi di perangkat anak, penyimpanan utama di perangkat ortu. Sync multi-ortu via CRDT. Tanpa backup cloud otomatis.
- **Transparan-saja.** Nama/merek/UI orisinal.
- **Streaming** (kamera/audio/layar) hanya jalur langsung; gagal → mode snapshot; dilarang video lewat Tor.

## 4. Pilihan arsitektur yang ditimbang

| Opsi | Isi | Kenapa tidak |
|---|---|---|
| A | Pertahankan Kotlin+Tauri, dashboard pindah Flutter | Dua basis logika (Kotlin + Dart), RP0/crypto ditulis 2x. Tak maintainable. |
| B | Tulis ulang penuh Flutter 5-platform | Logika kritis Android tetap native Kotlin; Dart FFI ke Rust canggung; iOS Family Controls tetap Swift. Flutter cuma untung di UI. |
| **C (dipilih)** | **Inti Rust bersama (UniFFI) + shim native tipis + Tauri** | Logika non-OS ditulis & diuji **sekali** di Rust, dipakai semua platform. Native tinggal panggil API OS. Rust = memory-safe, kuat untuk crypto/jaringan. Tauri dashboard sudah ada. |

Trade-off C: kurva belajar UniFFI + build lintas-platform (NDK/xcframework) lebih ribet
di awal; dibayar lunas oleh satu sumber kebenaran logika.

## 5. Arsitektur final

```
                 ┌─────────────────────────────────────────┐
                 │        INTI RUST (opg-core, UniFFI)        │
                 │  crypto E2E · pairing · transport RP0 ·    │
                 │  sync CRDT · policy engine · storage       │
                 │  (SQLCipher) · event/alert queue · i18n    │
                 └───────────────┬───────────────┬───────────┘
          UniFFI (Kotlin)        │   UniFFI (Swift)   │  Rust crate (langsung)
        ┌─────────▼─────────┐  ┌─▼──────────────┐  ┌─▼───────────────────┐
        │ Android (anak)    │  │ iOS (anak, nanti)│  │ Desktop dashboard    │
        │ shim Kotlin tipis │  │ shim Swift tipis │  │ Tauri (Rust+web UI)  │
        │ Accessibility,    │  │ Family Controls, │  │ UI ortu, pakai core  │
        │ UsageStats, VPN,  │  │ CloudKit (push)  │  │ langsung             │
        │ MediaProjection,  │  │ (kemampuan       │  │                      │
        │ DevicePolicy, FS  │  │  terbatas)       │  │                      │
        └───────────────────┘  └──────────────────┘  └──────────────────────┘
```

**Inti Rust (crate `opg-core`)** — modul:
- `crypto`: X25519 + Noise/ChaCha20-Poly1305. Keypair per perangkat lahir saat pairing.
- `pairing`: kode 6 digit / QR, tukar kunci, simpan peer tepercaya.
- `transport`: tangga RP0 sebagai lapisan swappable (trait `Channel`): LAN (mDNS/DNS-SD) → WebRTC (STUN publik, signaling Nostr) → relay keluarga → Tor onion → offline mailbox Nostr. Heartbeat + pemantau jaringan + ICE restart. Status jalur diekspos ke UI.
- `sync`: CRDT (Automerge-rs) untuk antar-perangkat ortu; antrean store-and-forward anak→ortu.
- `policy`: mesin kebijakan — blokir app, jadwal downtime, batas waktu, geofence, filter web. Anak hitung sendiri geofence/driving/laporan, kirim hasil saat terhubung.
- `storage`: SQLCipher, skema + migrasi, buffer terenkripsi.
- `events`: antrean alert/laporan + ekspor-impor backup terenkripsi (file).
- `i18n`: file terjemahan terpisah (id default).

**Shim native (tipis — hanya API OS):**
- **Android:** Foreground Service + AccessibilityService, NotificationListenerService, UsageStatsManager, VpnService (filter web), MediaProjection (layar), DevicePolicyManager (tier Device Owner), lokasi. Panggil `opg-core` via UniFFI.
- **iOS (nanti):** Family Controls/Screen Time + CloudKit private/shared (push). Didokumentasikan sebagai **Terbatas**.
- **Desktop:** Tauri pakai `opg-core` sebagai crate langsung (tanpa UniFFI).

**Push/wake:** Android+desktop = proses latar tersambung relay. iOS = CloudKit (tanpa kunci tertanam; CKShare ortu–anak). Android→iOS: PoC CloudKit Web Services; kalau tak andal → cadangan SMS untuk SOS.

## 6. Pakai ulang vs bangun baru

| Dari MVP lama | Nasib |
|---|---|
| Logika enforcement Kotlin (Accessibility, blok app, UsageStats) | **Pakai ulang** sebagai shim Android, disambung ke policy engine Rust. |
| Dashboard Tauri (Rust+web) | **Pakai ulang** kerangka; UI diperluas, panggil `opg-core`. |
| HTTP sync server LAN (port 48219) | **Ganti** jadi lapisan `transport` Rust (LAN tetap jalur pertama). |
| Riset teardown REA (`research/*`) | **Pakai ulang** sebagai panduan cara-kerja per fitur. |
| Pairing kode 6 digit | **Pakai ulang** konsep, pindah ke `opg-core::pairing`. |

## 7. Matriks Kesetaraan Fitur (ringkas, per kategori)

Status: ✅ Selesai · 🔄 Proses · ⬜ Belum (rencana) · ⚠️ Terbatas · ⛔ Tidak mungkin.
(Status "✅/🔄" merujuk logika MVP lama yang akan dipindah ke core; di arsitektur baru mayoritas masih ⬜.)

| Fitur | Android | iOS | Desktop (ortu) |
|---|---|---|---|
| Pairing (kode/QR), kelola perangkat | 🔄 | ⬜ | 🔄 |
| **1. Keamanan & Lokasi** | | | |
| Lokasi real-time + riwayat rute | ⬜ | ⚠️ (izin terbatas) | n/a (lihat) |
| Geofencing | ⬜ | ⚠️ | n/a |
| Kamera jarak jauh + senter | ⬜ (overt) | ⛔ (API tak ada) | n/a |
| Audio satu arah | ⬜ (overt) | ⛔ | n/a |
| SOS darurat (+cadangan SMS) | ⬜ | ⚠️ | n/a |
| Deteksi berkendara | ⬜ | ⚠️ | n/a |
| **2. Pemantauan Layar & Konten** | | | |
| Pencerminan layar (overt) | ⬜ | ⛔ | n/a |
| Deteksi kata kunci sosial/chat | ⬜ | ⛔ | n/a |
| Sinkronisasi notifikasi (jumlah/mute, tanpa isi) | ⬜ | ⛔ | n/a |
| Deteksi gambar tak pantas (ML on-device) | ⬜ | ⛔ | n/a |
| Pantau panggilan & SMS (metadata, blacklist/whitelist) | ⬜ | ⛔ | n/a |
| **3. Waktu Layar & Aplikasi** | | | |
| Blokir instan / per-app | 🔄 | ⚠️ (kategori) | n/a |
| Jadwal downtime | ⬜ | ⚠️ | n/a |
| Batas waktu per app / semua app | ⬜ | ⚠️ | n/a |
| Daftar app + selalu-diizinkan | ⬜ | ⚠️ | n/a |
| **4. Penjelajahan & Laporan** | | | |
| Filter web (kategori/whitelist) | ⬜ (VpnService) | ⛔ | n/a |
| Riwayat penelusuran (domain) | ⬜ | ⛔ | n/a |
| Laporan harian/mingguan (30 hari) | ⬜ | ⚠️ | ⬜ (tampil) |
| Pantau baterai | ⬜ | ⚠️ | ⬜ |
| Obrolan keluarga | ⬜ | ⬜ | ⬜ |

**Catatan iOS:** mayoritas ⛔/⚠️ karena Apple Family Controls tak mengizinkan kamera/mic/layar/lokasi-latar arbitrer, log aktivitas granular, atau baca notifikasi. Diputuskan terbuka, bukan kelemahan tersembunyi. Desktop = sisi ortu (tampil & atur), bukan perangkat yang dipantau.

## 8. Urutan modul (build order, per modul: selesai + teruji dulu)

- **M0 — Scaffold inti Rust + UniFFI.** `opg-core` + binding Kotlin, build Android & desktop hijau. TDD unit crypto/pairing.
  - Status M2 T2: 🔄 Binding Kotlin UniFFI dibuktikan terpanggil dari Android — `uniffi.opg_core` + `E2EPairing.kt` + unit test JVM (`generate_pairing_code` → 6 digit, seal/open round-trip) hijau lewat `testDebugUnitTest` memakai dylib host. ⚠️ Terbatas: `.so` per-ABI Android (aarch64/armv7/x86_64) belum dibuild — butuh NDK + `cmdline-tools`/`cargo-ndk` yang belum terpasang; APK on-device & test instrumented tertunda sampai pipeline NDK siap.
- **M1 — Pairing + transport LAN + E2E.** Anak↔ortu di satu Wi-Fi, terenkripsi. (Setara MVP lama, tapi di core.)
- **M2 — Policy engine + enforcement Android** (blok app, downtime, batas waktu) pakai shim Kotlin + Accessibility/UsageStats.
- **M3 — Storage + laporan** (SQLCipher, laporan harian/mingguan 30 hari, baterai).
- **M4 — RP0 jarak jauh** (WebRTC+Nostr signaling, lalu Tor mailbox, Tailscale opsional).
- **M5 — Lokasi & geofence & SOS** (+cadangan SMS).
- **M6 — Filter web** (VpnService) + riwayat domain.
- **M7 — Notifikasi (jumlah/mute) + metadata panggilan/SMS + blacklist.**
- **M8 — Streaming overt** (kamera/audio/layar, jalur langsung; snapshot fallback).
- **M9 — ML gambar on-device, deteksi kata kunci** (opsional).
- **M10 — iOS (Family Controls + CloudKit)** sebatas yang mungkin.
- **Mopt — Family chat.**

## 9. Risiko & trade-off

- **Build lintas-platform UniFFI** (NDK Android, xcframework iOS) ribet di awal → M0 khusus menuntaskan pipeline sebelum fitur.
- **RP0 jarak jauh rapuh** (NAT, relay publik, Tor lambat) → transport berlapis + heartbeat + fallback snapshot; LAN selalu jalur utama.
- **iOS kemampuan terbatas** → dikomunikasikan sejak awal di Matriks; jangan janjikan parity penuh.
- **Baterai** (foreground service, lokasi, VPN) → hemat: event-driven, batasi frekuensi.
- **Hormati relay sukarela** (Nostr/Tor) → batasi ukuran & frekuensi data.

## 10. Yang diserahkan ke builder / keputusan terbuka

1. **CRDT:** Automerge-rs vs protokol sync SQLite sendiri. (Rekomendasi: Automerge-rs.)
2. **Nama & merek final** (README masih "placeholder name"). Perlu nama orisinal.
3. **Daftar kategori filter web berlisensi terbuka** mana yang dipakai.
4. **Model ML gambar** on-device (TFLite/Core ML) mana — belakangan (M9).
5. **Lisensi** tetap MIT? (README minta ditinjau sebelum rilis.)

---
*Setelah di-approve: dokumen ini disalin ke `docs/superpowers/specs/` di repo, lalu lanjut ke rencana TDD per modul (mulai M0).*
