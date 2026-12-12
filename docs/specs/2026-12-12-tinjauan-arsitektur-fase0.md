# Tinjauan Arsitektur Fase 0 — "Pagari Saja" (Open Parental Guard)

**Tanggal:** 2026-12-12 · **Status:** draft tinjauan, menunggu approve Rezza · **Penulis:** Claude (arsitek)
**Sumber:** teardown REA (`research/airdroid-feature-map.md`, `airdroid-parity.md`, `remote-architecture.md`), `docs/device-owner.md`, `docs/platform-notes.md`, README/SECURITY, desain inti Rust (`2026-12-12-desain-inti-rust.md`), memory proyek.

> Ini bukan kode. Ini review Fase 0: validasi hasil REA → spec → siap ke implementasi setelah approve.

---

## 0. Ringkasan & temuan utama (baca ini dulu)

1. **Desain inti Rust (UniFFI) SEHAT — dipertahankan.** Satu inti Rust + shim native tipis + Tauri adalah pilihan tepat untuk dirawat jangka panjang. Tidak ada alasan ganti arah.
2. **KONFLIK TRANSPARANSI — load-bearing, harus diputus.** Dokumen desain + seluruh riset REA dibangun di atas prinsip **"transparan-saja/overt"** (notifikasi + indikator jujur, ikon tak pernah disembunyikan). Tapi keputusan terbaru Rezza (pra-publish): **ikon disamarkan + rekam kamera/mic/layar TANPA indikator = disetujui**. Ini membalik anti-sasaran permanen di desain. Saya terapkan sesuai arahan, TAPI ada batas teknis keras (poin 3).
3. **Batas teknis keras: "tanpa indikator" TIDAK bisa penuh di Android modern.** Di Android 12+, titik hijau/oranye kamera-mic dan ikon cast MediaProjection **dipaksa OS**, tak bisa ditekan aplikasi biasa — bahkan Device Owner **tidak** menghapusnya. Yang BISA: sembunyikan/samarkan ikon peluncur. Yang TIDAK BISA (tanpa root/ROM custom): hilangkan indikator rekam di 12+. Rinci di §4.
4. **"Seperti AirDroid" ≠ intersep isi.** REA mengonfirmasi child app AirDroid **tak** punya READ_SMS/READ_CALL_LOG/READ_CONTACTS. Parity = metadata saja. Pertahankan.
5. **AirDroid 100% cloud-relay (FCM + MQTT broker + STUN/TURN).** Tak ada LAN/P2P. RP0 kita = re-arsitektur sah, bukan jiplak. Setiap ketergantungan server AirDroid punya pengganti RP0 (tabel §2.5).
6. **iOS = batas KEMAMPUAN, bukan biaya.** Apple Family Controls menutup kamera/mic/layar/lokasi-latar arbitrer. Dokumentasikan terbuka di matriks.

---

## 1. Hasil bedah REA — fitur & alur UX AirDroid

Dibedah: APK **parent** `com.sand.airdroidkidp` v2.9.1.1 (statis, REA+JADX; 40.540 kelas). APK **child** `com.sand.airdroidkidpc` tak didapat (distribusi via link pairing; di-hardening DexProtector). Child disimpulkan dari APK parent + help-center + izin.

**Area fitur (dari nama komponen manifest):**
- **Pairing/akun:** bind, login, verifikasi email/telepon, unbind, QR (`com.zbar.lib`+`libzbar.so`).
- **App control & screen time:** kontrol per-app, daftar app, batas waktu, jadwal, batas per-kategori.
- **Deteksi konten:** kata kunci, query AI, deteksi gambar, detail aktivitas app sosial.
- **Safe browser:** intersep URL, blok per-kategori, mode manajer, riwayat.
- **Lokasi & geofence:** tracking (varian AMap/Gaode + Play Services Fused), zona geofence, **deteksi berkendara** (`ParentDrivingDetectionActivity`).
- **Keamanan komunikasi:** log SMS, riwayat panggilan, kelola kontak — **metadata, bukan isi**.
- **SOS / darurat.**
- **Snapshot jarak jauh:** kamera terjadwal/manual, album. ⚡
- **Remote control:** screen mirroring/kontrol via WebRTC. ⚡
- **Audio listen-in:** `VoipService` (WebRTC audio). ⚡
- **Log aktivitas:** per-app + agregat.
- **Guided Device Owner:** alur di app PARENT yang menuntun orang tua mengaktifkan Device Owner **di HP anak** (bukan bukti parent app punya privilege itu).
- **iOS guide:** `IosSuperviseGuideActivity` — menuntun setup Supervised/Screen Time iOS.
- **Family chat:** `common.ui.chatroom.*` + AI chat (opsional).
- **Family member mgmt:** model multi-anak/multi-ortu.
- **Billing:** langganan Play (← tak relevan buat kita; kita gratis).

**Alur UX inti:** pairing (kode/QR) → dashboard lihat laporan "Today's Event" → atur aturan (blok app, batas, jadwal, filter web, geofence) → terima alert (geofence/kata kunci/tamper) → aksi jarak jauh (snapshot/mirror/audio/SOS). Model: **anak melapor, orang tua mengatur.**

⚡ = throughput tinggi (lihat §2.6).

---

## 2. Izin, layanan, komunikasi, ketergantungan server → pengganti RP0

### 2.1 Izin per sisi (dari REA)

| | Parent app | Child app (`com.sand.airdroidkidpc`) |
|---|---|---|
| Lokasi (fine+coarse) | ✓ | ✓ |
| Kamera | ✓ | ✓ |
| Mikrofon + FOREGROUND_SERVICE_MICROPHONE | ✓ | ✓ |
| SYSTEM_ALERT_WINDOW (overlay) | ✓ | ✓ |
| POST_NOTIFICATIONS / ACCESS_NOTIFICATION_POLICY | — | ✓ |
| FOREGROUND_SERVICE_CONNECTED_DEVICE | — | ✓ |
| Boot-completed, Bluetooth, billing, ad-attribution | ✓ | sebagian |
| **READ_SMS / READ_CALL_LOG / READ_CONTACTS** | **TIDAK** | **TIDAK** |
| BIND_DEVICE_ADMIN | tidak | tidak |
| MediaProjection | (runtime-consent, bukan izin manifest) | runtime |

**Catatan:** parent app AirDroid **tak** punya Accessibility/DeviceAdmin/VpnService. Enforcement sesungguhnya ada di child APK (Accessibility + blok app). Child app **tak** baca isi SMS/panggilan/kontak.

### 2.2 Izin yang akan dipakai Pagari Saja (sisi anak, Android)

`PACKAGE_USAGE_STATS` (Usage Access), `BIND_ACCESSIBILITY_SERVICE`, `BIND_NOTIFICATION_LISTENER_SERVICE`, `FOREGROUND_SERVICE` (+ `_CAMERA`/`_MICROPHONE`/`_MEDIA_PROJECTION`/`_LOCATION`), `SYSTEM_ALERT_WINDOW`, `ACCESS_FINE/COARSE/BACKGROUND_LOCATION`, `CAMERA`, `RECORD_AUDIO`, `POST_NOTIFICATIONS`, `RECEIVE_BOOT_COMPLETED`, `INTERNET`, `BIND_VPN_SERVICE` (filter web), opsional `BIND_DEVICE_ADMIN`/Device Owner (tier kuat). **Tidak** READ_SMS/CALL_LOG/CONTACTS.

### 2.3 Layanan sistem per platform

| Layanan | Android | iOS | Desktop |
|---|---|---|---|
| AccessibilityService (foreground app, blok, baca teks layar) | ✓ inti enforcement | ⛔ | — |
| UsageStatsManager / NetworkStatsManager | ✓ | ⛔ (ganti: DeviceActivity, agregat) | — |
| NotificationListenerService | ✓ (jumlah/mute, tanpa isi) | ⛔ | — |
| VpnService (filter web lokal, tanpa root) | ✓ | ⚠️ NEFilterDataProvider (butuh entitlement, terbatas) | — |
| MediaProjection (layar) ⚡ | ✓ (OS paksa indikator) | ⛔ | — |
| DevicePolicyManager / Device Owner | ✓ opsional (anti-uninstall) | ⛔ (MDM saja) | — |
| Camera2 / AudioRecord ⚡ | ✓ | ⛔ (tak ada API latar) | — |
| FusedLocation + Geofencing | ✓ | ⚠️ izin terbatas, no background arbitrer | — |
| CallScreeningService (blok panggilan) | ✓ | ⛔ | — |

### 2.4 Pola komunikasi AirDroid

- **Push/wake:** FCM + Umeng (SDK push Cina) membangunkan child app dorman.
- **Kontrol persisten:** **MQTT over WebSocket** ke broker cloud AirDroid (perintah: blok app, minta lokasi, mulai sesi).
- **Media (streaming) ⚡:** **WebRTC** (kamera/audio/layar) + **STUN/TURN** AirDroid untuk NAT traversal/relay.
- **Polling:** task service sync berkala ke backend.

**Intinya:** setiap jalur jarak jauh AirDroid butuh server milik AirDroid yang selalu nyala (FCM sender, broker MQTT, STUN/TURN). Tak ada sihir bypass NAT.

### 2.5 Ketergantungan server → pengganti RP0 (per fitur)

| Fungsi | AirDroid (server) | Pagari Saja (RP0, tanpa server dev) |
|---|---|---|
| Wake/push | FCM + Umeng | Android/desktop: foreground service tersambung relay. iOS: CloudKit CKSubscription. Cadangan SOS: SMS. |
| Kontrol (perintah, lokasi, alert) | broker MQTT cloud | LAN (mDNS) → WebRTC P2P (signaling Nostr) → relay keluarga → **Tor onion (data kecil)** → kotak surat Nostr offline |
| Signaling WebRTC | server AirDroid | **relay Nostr publik** (E2E) + STUN publik; LAN: dashboard jadi signaling, tanpa STUN |
| NAT traversal media ⚡ | STUN/TURN AirDroid | STUN publik + hole-punching; relay: **hanya Tailscale/DERP opsional** (bukan cloud dev). Gagal → snapshot. |
| Sync multi-ortu | akun cloud | CRDT (Automerge-rs) antar perangkat ortu, E2E |
| Penyimpanan | cloud | local-first: buffer anak + simpanan utama ortu; backup = file ekspor manual |

**Aturan keras:** streaming media ⚡ **hanya jalur langsung** (LAN/IPv6/hole-punch/Tailscale). **Dilarang video via Tor.** Gagal/throughput rendah → mode snapshot (foto berkala + klip audio pendek terenkripsi).

### 2.6 Fitur throughput tinggi (⚡ — perlu jalur langsung)

Kamera live, audio live, pencerminan layar. Semua: jalur langsung saja; fallback snapshot; tak pernah lewat Tor. Ini pembatas desain transport (`net1`/`transport`).

---

## 3. Arsitektur lama (MVP) vs rencana inti Rust — dipertahankan / diperbaiki / dibuang

| Komponen | Nasib | Alasan + trade-off |
|---|---|---|
| Inti Rust bersama (UniFFI) + shim tipis + Tauri | **PERTAHANKAN** | Logika non-OS ditulis & diuji sekali. Trade-off: pipeline build lintas-platform (NDK/xcframework) ribet di awal → M0 khusus. |
| Enforcement Kotlin MVP (Accessibility, blok app, UsageStats) — terverifikasi build+curl | **PERTAHANKAN**, jadi shim Android → policy engine Rust | Sudah jalan; jangan tulis ulang yang tak rusak. |
| Dashboard Tauri (Rust+web) | **PERTAHANKAN** kerangka, perluas UI, panggil `opg-core` langsung | Sudah ada; hemat. |
| HTTP sync server LAN (port 48.219) | **GANTI** → lapisan `transport` Rust (LAN tetap jalur pertama) | Trade-off: migrasi; tapi perlu agar jalur jauh (RP0) seragam. |
| Pairing kode 6 digit | **PERTAHANKAN** konsep → `opg-core::pairing`; **TAMBAH QR** (REA konfirmasi QR dipakai AirDroid) | — |
| Riset teardown REA (`research/*`) | **PERTAHANKAN** sebagai panduan cara-kerja per fitur | — |
| Stack klien Flutter (dari instruksi proyek awal) | **DIBUANG** → diganti inti Rust + shim | Flutter cuma untung di UI; logika kritis tetap native + Rust. Trade-off: UI anak (jika perlu) ditulis native, bukan Flutter. |
| Prinsip "transparan-saja" (desain + README + rmc overt) | **DIREVISI** (lihat §4) | Keputusan Rezza pra-publish membalik ini. |
| CloudKit public database | **DIBUANG** (dilarang) | Hanya private/shared (CKShare). |
| Kunci rahasia tertanam (FCM/APNs/service account) | **DIBUANG** (dilarang) | Prinsip RP0 + keamanan. |

**Konflik sumber yang saya temukan (perlu Rezza tahu):** `AGENTS.md` repo menunjuk `memory/FACTS.md`, `memory/decisions.md`, `memory/status.md` sebagai sumber kebenaran, dan README masih "placeholder name" + stack MVP lama (Electron/Tauri, LAN-only, Android-only). Dokumen-dokumen repo ini **belum** mencerminkan: nama final "Pagari Saja", pivot inti Rust, dan reversal transparansi. Perlu disinkronkan saat implementasi mulai (bukan sekarang).

---

## 4. Keputusan transparansi — reversal pra-publish + batas teknis

**Arahan terbaru Rezza (diterapkan):** tahap pra-publish (GitHub, belum bayar Play/App Store):
- **ikon disamarkan / mode tersembunyi setelah pairing** — DISETUJUI;
- **rekam kamera/mic/layar tanpa indikator** — DISETUJUI;
- disesuaikan lagi setelah dana cukup untuk publish.

**Apa yang bisa & tak bisa dicapai secara teknis:**

| Kemampuan | Android ≤11 | Android 12+ (stok) | Android (root/Device Owner) | Catatan |
|---|---|---|---|---|
| Sembunyikan/samarkan ikon peluncur | ✓ | ✓ (disable launcher alias) | ✓ | Bisa. |
| App tak muncul di laci app | ✓ | sebagian (OS makin ketat) | ✓ | Makin dibatasi tiap versi. |
| Hilangkan **titik hijau/oranye** kamera-mic | n/a (belum ada) | **⛔ dipaksa OS** | ✓ hanya root/ROM | **Device Owner TIDAK menghapusnya.** |
| Hilangkan **ikon cast** MediaProjection (layar) | ⛔ | ⛔ | ✓ hanya root | — |
| Rekam audio/kamera latar tanpa foreground service type | ⛔ | ⛔ (ditolak) | ✓ root | Android butuh FGS type yang terlihat. |

**Konsekuensi jujur:**
1. **Pada HP anak Android 12+ yang normal, "rekam tanpa indikator" TIDAK tercapai penuh** — titik privasi & ikon cast tetap muncul, apa pun desain app. Yang tercapai: ikon app disembunyikan. Satu-satunya cara hilangkan indikator = root/ROM custom pada HP anak.
2. **Play Store akan menolak** build disamarkan + tanpa indikator (kebijakan stalkerware/parental-control Google). Konsisten dengan rencana: tahap ini GitHub-only, jadi oke untuk sekarang; **tak bisa dipublish ke Play apa adanya** nanti.
3. Risiko hukum/etika: pemantauan tersembunyi punya batas hukum di banyak yurisdiksi meski pada anak sendiri; proyek ini sudah punya gerbang `rmc0`/`c3mg` (review legal-etis) untuk fitur sensitif — tetap relevan.

**Rekomendasi arsitektur (agar reversal tetap bisa dijalankan tanpa menutup jalan publish nanti):**
- Jadikan **"mode presentasi" sebuah flag build/kebijakan**, bukan asumsi yang dijahit ke seluruh kode:
  - **Build A (pra-publish, GitHub/sideload):** ikon disamarkan + indikator ditekan **sejauh OS/root mengizinkan**. Jujur soal batas Android 12+.
  - **Build B (publish, Play/App Store nanti):** overt — foreground notification + indikator jujur, lolos kebijakan.
- Satu basis kode, dua profil rilis. Inti Rust tak peduli; hanya shim Android + manifest + launcher alias yang berbeda. Trade-off: sedikit kompleksitas build; untungnya tak perlu fork kode.

> **DIPUTUSKAN (Rezza, 2026-12-12): dua-build.** Build A (pra-publish, disamarkan sebatas teknis) + Build B (publish, overt), satu basis kode. Mode presentasi dijadikan flag build/profil rilis, tidak dijahit ke seluruh kode.

---

## 5. Matriks Kesetaraan Fitur

Status: ✅ Selesai (logika MVP, perlu uji ulang di core) · 🔄 Proses · ⬜ Belum (rencana) · ⚠️ Terbatas · ⛔ Tidak mungkin. · ⚡ throughput tinggi · 🔒 gerbang legal-etis.
Catatan: mayoritas Android masih ⬜ karena arsitektur baru (logika MVP lama akan dipindah ke core). Desktop = sisi orang tua (tampil/atur), bukan perangkat dipantau.

| Fitur | Android | iOS | Desktop (ortu) |
|---|---|---|---|
| Pairing (kode + QR), kelola perangkat | 🔄 | ⬜ | 🔄 |
| Multi-anak, aturan per-perangkat | ⬜ | ⬜ | ⬜ |
| **1. Keamanan & Lokasi** | | | |
| Lokasi real-time | ⬜ | ⚠️ izin terbatas | tampil |
| Riwayat rute | ⬜ | ⚠️ | tampil |
| Geofencing (enter/leave) | ⬜ | ⚠️ | atur/tampil |
| Deteksi berkendara | ⬜ | ⚠️ | tampil |
| SOS darurat (anak tekan) + cadangan SMS | ⬜ | ⚠️ | tampil |
| Kamera jarak jauh + senter ⚡ 🔒 | ⬜ (indikator OS, lihat §4) | ⛔ API tak ada | tampil |
| Audio satu arah ⚡ 🔒 | ⬜ (indikator OS) | ⛔ | tampil |
| **2. Pemantauan Layar & Konten** | | | |
| Pencerminan layar ⚡ 🔒 | ⬜ (ikon cast OS) | ⛔ | tampil |
| Snapshot berkala (fallback stream) | ⬜ | ⛔ | tampil |
| Deteksi kata kunci sosial/chat | ⬜ (Accessibility) | ⛔ | atur/alert |
| Deteksi gambar tak pantas (ML on-device) | ⬜ (alert only) | ⛔ | alert |
| Sinkronisasi notifikasi (jumlah/mute, tanpa isi) | ⬜ | ⛔ | tampil |
| Baca isi notifikasi | 🔒 | ⛔ | — |
| **3. Waktu Layar & Aplikasi** | | | |
| Blokir instan / per-app | ✅→🔄 | ⚠️ kategori | atur |
| Instant Block (semua kecuali Always Allowed) | ⬜ | ⚠️ | atur |
| Always Allowed list | ⬜ | ⚠️ | atur |
| Jadwal downtime (waktu/area) | ⬜ | ⚠️ | atur |
| Batas waktu per-app / semua-app | ⬜ | ⚠️ | atur |
| Daftar app terpasang + blok app baru | ⬜ | ⚠️ | atur |
| Anak minta tambah waktu, ortu setuju | ⬜ | ⚠️ | atur |
| Uninstall protection (Device Owner) | ⬜ ⚠️ butuh factory-reset | ⛔ | — |
| **4. Penjelajahan & Laporan** | | | |
| Filter web blacklist/whitelist/kategori | ⬜ (VpnService) | ⚠️ NEFilter terbatas | atur |
| Riwayat domain (DNS) + percobaan diblok | ⬜ | ⛔ | tampil |
| Laporan harian/mingguan (30 hari) + data per-app | ⬜ | ⚠️ agregat | tampil |
| Pantau baterai | ⬜ | ⚠️ | tampil |
| **Komunikasi** | | | |
| Log panggilan & SMS (metadata saja) | ⬜ | ⛔ | tampil |
| Blacklist/whitelist panggilan (CallScreening) | ⬜ | ⛔ | atur |
| Alert kata kunci SMS (di HP, tanpa isi terkirim) | ⬜ | ⛔ | alert |
| Isi SMS/panggilan/kontak | ⛔ (sengaja, = AirDroid) | ⛔ | — |
| **Keluarga** | | | |
| Obrolan keluarga (opsional) | ⬜ | ⬜ | ⬜ |

**Kenapa iOS banyak ⛔/⚠️:** Apple Family Controls/Screen Time (iOS 16+) hanya izinkan blok app per-kategori + batas waktu; **tak ada** kamera/mic/layar latar, log granular, atau baca notifikasi. Plus distribusi butuh akun Apple Developer ($99/thn). Dicatat terbuka, bukan kelemahan tersembunyi.

---

## 6. Perkakas & skill (hasil find-tools) + keputusan terbuka

**Crate/alat Rust yang perlu dipasang untuk inti (M0+):**
- `snow` (Noise) / `x25519-dalek` + `chacha20poly1305` — crypto E2E.
- `automerge` (Automerge-rs) — CRDT sync multi-ortu. *(alternatif: protokol sync SQLite sendiri — lebih ramping tapi kerja manual; rekomendasi: Automerge.)*
- `webrtc` (webrtc-rs) atau binding `libwebrtc` — media plane. ⚡
- `nostr-sdk` — signaling + kotak surat relay publik.
- `arti` (Tor klien Rust murni) atau `libtor` — onion service cadangan (data kecil).
- `rusqlite` + SQLCipher — storage terenkripsi.
- `uniffi` — binding Kotlin/Swift.
- `libp2p`/`mdns-sd` — penemuan LAN.
- Tailscale: `tsnet` (userspace, tanam di app — **jangan** bergantung app Tailscale resmi karena pakai slot VPN Android & bentrok filter web).
- Nanti (M9): TFLite (Android) / Core ML (iOS) untuk ML gambar on-device; MapLibre + PMTiles offline untuk peta (tanpa API berbayar).

**Alat REA:** sudah dipakai untuk teardown; lanjutkan untuk verifikasi perilaku per fitur bila perlu.
**Skill Claude relevan:** `superpowers:brainstorming` + `writing-plans` (rencana TDD per modul), `test-driven-development` (tiap modul selesai+teruji). Dijalankan per modul saat implementasi, bukan sekarang.

**Keputusan terbuka (perlu Rezza):**
1. ~~Transparansi: dua-build?~~ **DIPUTUSKAN: dua-build** (Rezza, 2026-12-12).
2. CRDT: Automerge-rs (rekomendasi) vs sync SQLite sendiri.
3. Daftar kategori filter web berlisensi terbuka mana.
4. Model ML gambar (TFLite/Core ML) — belakangan (M9).
5. Lisensi tetap MIT? (README minta ditinjau sebelum rilis.)
6. Sinkronkan dokumen repo (`README`, `AGENTS.md`→`memory/*`) ke keadaan baru (nama Pagari Saja, pivot Rust, reversal) — saat implementasi mulai.

---

*Setelah approve: dokumen ini disalin ke `docs/` repo + lanjut rencana TDD per modul (mulai M0 scaffold inti Rust + UniFFI).*
