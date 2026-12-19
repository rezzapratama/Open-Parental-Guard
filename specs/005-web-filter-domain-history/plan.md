> Catatan historis: path di dokumen ini adalah keadaan sebelum pemindahan. Peta lama → baru: specs/PATH-HISTORY.md.

# Implementation Plan: Filter Web dan Riwayat Domain

**Branch**: `005-web-filter-domain-history` | **Date**: 2026-12-16 | **Spec**: [spec.md](./spec.md)
**Input**: Feature specification from `specs/005-web-filter-domain-history/spec.md`

## Summary

M6 menambah filter web lokal tanpa root dan riwayat domain. Logika non-OS ditulis di
modul baru `opg-core::webfilter`: normalisasi nama domain, pencocokan daftar blokir
(memakai ulang `policy::matcher::check_domain`), parsing pertanyaan DNS, penyusunan jawaban
NXDOMAIN, agregasi kunjungan, dan status filter. Android memasang `VpnService` bertipe
`specialUse` yang hanya menangkap lalu lintas DNS (route terbatas ke alamat DNS VPN),
meneruskan kueri yang diizinkan lewat soket upstream yang di-`protect`, dan menolak domain
terblokir. Dashboard mengirim kapabilitas `web`/`web_history` lewat `/rules`, menerima
kunjungan dan status lewat `/status`, menyimpan kunjungan sebagai record `domain`
(retensi 30 hari dari M3), dan menampilkan serta menghapusnya.

## Technical Context

**Language/Version**: Rust 2021 (`opg-core`), Kotlin (`android-agent`), TypeScript + Tauri v2
(`desktop-dashboard`).

**Primary Dependencies**: `serde`/`serde_json`, `uniffi`, Android `VpnService`,
`DatagramSocket`, `android.net.VpnService.prepare`. Tidak ada dependensi Rust baru.

**Storage**: `opg-core::Storage` (M3). Kunjungan domain disimpan dashboard sebagai
`RecordKind::Domain`; agen menyimpan antrean agregat di SharedPreferences JSON dan
membersihkannya setelah dashboard menjawab 200.

**Testing**: `cargo test` untuk `opg-core` dan dashboard, JUnit untuk Android, ditambah
skenario manual VPN di emulator. Gerbang: `cargo fmt --check`, `cargo clippy -D warnings`,
`cargo test`.

**Target Platform**: Android `minSdk 26`, `targetSdk 35`, JDK 17; dashboard desktop macOS.

**Project Type**: mobile + desktop dengan inti Rust bersama.

**Performance Goals**: SC-004, tambahan baterai di bawah 5 persen per jam. Filter hanya
membaca paket DNS kecil; tidak ada relay TCP atau inspeksi isi.

**Constraints**: Tanpa root, tanpa MITM, tanpa server pihak ketiga. Hanya nama domain yang
tersimpan. Kapabilitas bawaan mati.

**Scale/Scope**: Satu VPN aktif per ponsel (batasan Android). Beberapa domain per menit;
antrean agregat dibatasi 500 domain sebelum dipangkas yang terlama.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

- **I. Inti Bersama, Shim Tipis**: PASS. Parsing DNS, pencocokan, normalisasi, agregasi di
  `opg-core::webfilter`. Shim hanya `VpnService`, soket, dan notifikasi.
- **II. Tanpa Server Developer**: PASS. Upstream DNS adalah resolver publik atau jaringan;
  data kunjungan hanya ke dashboard terpasang.
- **III. Local-First**: PASS. Record domain di perangkat orang tua, tanpa backup cloud.
- **IV. Enkripsi End-to-End**: PASS. `/status` dan `/rules` yang ada dipakai; tidak ada
  kanal baru.
- **V. Terbuka dan Dapat Diaudit**: PASS. Batas tanpa root (DoH, QUIC, IP literal)
  didokumentasikan; tidak ada isi lalu lintas yang disimpan.
- **VI. Test-First untuk Logika Inti**: PASS. Parser DNS, pencocokan, agregasi, dan
  pembentukan jawaban punya uji unit.

Tidak ada pelanggaran. Complexity Tracking kosong.

## Project Structure

### Documentation (this feature)

```text
specs/005-web-filter-domain-history/
├── spec.md
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── sync-wire.md
│   └── vpn-service.md
├── checklists/
│   └── requirements.md
└── tasks.md             # /speckit-tasks, bukan plan
```

### Source Code (repository root)

```text
opg-core/
└── src/
    └── webfilter/
        ├── mod.rs        # tipe publik dan ekspor UniFFI
        ├── model.rs      # WebVisit, WebStatus, error
        ├── domain.rs     # normalisasi dan pencocokan daftar blokir
        ├── dns.rs        # parse pertanyaan DNS dan susun NXDOMAIN
        └── history.rs    # agregasi kunjungan per domain

android-agent/app/src/main/
├── AndroidManifest.xml                             # service VpnService, BIND_VPN_SERVICE
└── java/org/openparentalguard/agent/
    ├── MainActivity.kt                             # tombol + izin/consent VPN
    ├── service/
    │   └── WebFilterService.kt                     # VpnService: TUN DNS-only, upstream protect
    └── sync/
        ├── WebFilterState.kt                       # status aktif/dijeda/dicabut untuk /status
        ├── DomainHistoryStore.kt                   # antrean agregat JSON di prefs
        ├── RulesStore.kt                           # kapabilitas web/web_history
        ├── SyncProtocol.kt                         # parse kapabilitas, kirim visit/status
        └── SyncClient.kt                           # mulai/hentikan filter, kirim antrean

desktop-dashboard/
├── index.html                                      # bagian riwayat domain
├── src/main.ts                                     # daftar, hapus, status filter
└── src-tauri/src/
    ├── sync.rs                                     # web/web_history, domain_visits, web_status
    └── lib.rs                                      # perintah riwayat dan status

opg-core/src/policy/model.rs                        # Capabilities + web/web_history
```

**Structure Decision**: Pertahankan struktur yang ada. `opg-core::webfilter` mengikuti pola
`location`/`policy`. Android menaruh layanan sistem di `service/` dan state/antrean di
`sync/`. Dashboard tetap satu halaman.

## Complexity Tracking

Tidak ada pelanggaran konstitusi atau penyimpangan struktur.

## Progress Tracking

### Phase Status

- [X] Phase 0: Research (`research.md`)
- [X] Phase 1: Design & Contracts (`data-model.md`, `contracts/`, `quickstart.md`)
- [ ] Phase 2: Tasks (`tasks.md`, dijalankan oleh `/speckit-tasks`)
- [ ] Phase 3: Implementation
