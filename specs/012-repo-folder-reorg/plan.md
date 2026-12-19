> Catatan historis: path non-merek adalah keadaan sebelum pemindahan. Referensi merek sudah dipetakan ke lokasi baru. Peta lama → baru: specs/PATH-HISTORY.md.

# Implementation Plan: Repositori Rapi dan Modular (012)

**Branch**: `012-repo-folder-reorg` (ada, dibuat dari `main` pada `32be033`)
**Spec**: `specs/012-repo-folder-reorg/spec.md`
**Plan**: `specs/012-repo-folder-reorg/plan.md`
**Tanggal**: 2026-12-18
**Tumpukan**: Rust Inti (`opg-core`, `opg-net`), UniFFI, Kotlin, Swift, Tauri + React, bash, Python, GitHub Actions

## Ringkasan

Pemindahan utama sudah selesai di commit `32be033`. Commit itu memindahkan 44 berkas dan memperbarui 12 berkas referensi. Tinjauan ulang menemukan tiga pekerjaan yang belum ada di repositori: catatan pemindahan per berkas, cabang fitur, dan kontrak path. Tinjauan juga menemukan dua perbaikan kecil: folder lokal kosong `opg/`, dan folder sumber `opg-cli/` yang diabaikan `.gitignore`. Maintainer memutuskan `opg-cli` dilacak (D-1). Fitur ini tidak mengubah kode Rust, format wire, skema storage, atau permukaan UniFFI.

## Konteks Teknis

**Jenis proyek**: repositori campuran (library Rust, aplikasi Android, aplikasi iOS, aplikasi desktop). Fitur ini adalah penataan repositori tanpa perubahan logika.

**Skala**: 356 berkas tercommit sebelum plan ini. 44 berkas berpindah. 12 berkas referensi berubah.

**Batasan**:

- Tidak ada perubahan berkas `.rs`, `Cargo.toml`, atau `Cargo.lock` (FR-010).
- Tidak ada dependensi, bahasa, atau Cargo workspace baru.
- Riwayat git `32be033` tidak ditulis ulang.
- `opg-cli/` dilacak. Hanya `target/` dan `.DS_Store` di dalamnya yang diabaikan `.gitignore`.

**NEEDS CLARIFICATION**: tidak ada. Seluruh keputusan D-1 sampai D-7 di `research.md` sudah final.

## Klasifikasi Pekerjaan

### 1. Pertahankan (sudah memenuhi spec)

| Bagian | Bukti | Kriteria |
|---|---|---|
| Crate Rust Inti `opg-core` dan `opg-net` | `32be033` tidak menyentuh berkas `.rs` atau `Cargo.*`. Uji: 208 dan 12 lulus, 0 gagal. | FR-009, FR-010 |
| Aplikasi `android-agent/`, `desktop-dashboard/`, `remote/` | Tidak berubah. Tidak merujuk path yang berpindah. | FR-009, FR-010 |
| 44 pemindahan di `32be033` | Tujuan: `assets/brand/` (36), `docs/brand/` (2), `scripts/diagnostics/` (2), `scripts/brand/` (2), `ios-agent/scripts/` (2). | FR-002, FR-003, FR-004 |
| Pembaruan 12 berkas referensi | `README.md`, `.gitignore`, `docs/decisions.md`, `.specify/memory/constitution.md`, 4 berkas `specs/001-branding-pagari-saja/`, 4 berkas `ios-agent/`. | FR-007 |
| Skrip bantuan | 5 skrip lulus `bash -n`. 2 berkas Python lulus pemeriksaan sintaks. `svg_audit.py --help` berjalan dari `scripts/brand/`. | FR-009 |
| Aturan `.gitignore` untuk berkas lokal | 0 berkas `.DS_Store`, `local.properties`, `node_modules/`, `dist/`, `target/` tercommit. | FR-005 |
| Aturan `.gitignore` untuk `opg-cli/` | Aturan mengabaikan folder sumber yang dirujuk README dan konstitusi XII. | Hapus aturan `opg-cli/`. `**/target/` tetap mengabaikan hasil build. | FR-002 |
| Alur kerja CI | `android.yml`, `core-ci.yml`, `rust.yml`. Masing-masing satu tanggung jawab. Tidak bergantung pada path yang berpindah. | FR-002, FR-008 |
| Catatan keputusan `docs/decisions.md` | Entri "Perapian folder repo sesuai spec 012" dan entri D-1 sudah ada. | FR-006 |

### 2. Rapikan ulang (sudah ada, tetapi belum lengkap atau keliru)

| Bagian | Masalah | Perbaikan | Kriteria |
|---|---|---|---|
| Perintah CLI di `README.md` | Tiga perintah `opg-cli` dan baris status CLI gagal di klon baru. | Selesai: `opg-cli/` dilacak, dan kedua bagian README dipulihkan (D-1). | FR-007, SC-004 |
| Proses cabang | `32be033` masuk langsung ke `main` dan `origin/main`. Konstitusi melarang push langsung ke `main`. | Kerjakan sisa pekerjaan di cabang `012-repo-folder-reorg` dan pull request. | FR-010, konstitusi XI |
| Folder lokal `opg/` | Hanya berisi `.DS_Store`. Tidak ada berkas tercommit. | Hapus folder lokal ini setelah izin eksplisit pengguna. | FR-002 |

### 3. Bangun dari awal (belum ada di repositori)

| Bagian | Alasan | Bentuk hasil | Kriteria |
|---|---|---|---|
| Catatan pemindahan per berkas | `spec.md` hanya memuat 12 baris pola. | `data-model.md` dengan 44 baris (selesai di plan ini). | FR-006, SC-001 |
| Cabang fitur `012-repo-folder-reorg` | Sebelum plan ini, pekerjaan hanya ada di `main`. | Cabang baru dari `main` (sudah dibuat). | Konstitusi XI |
| Kontrak path dan panduan validasi | Belum ada dokumen yang mencatat lokasi tetap dan cara verifikasi. | `contracts/paths.md` dan `quickstart.md` (selesai di plan ini). | FR-007, FR-008 |

## Constitution Check

*GATE: Lulus sebelum Fase 0. Diperiksa ulang sesudah Fase 1.*

| Prinsip | Status | Bukti |
|---|---|---|
| I. Inti Bersama, Shim Tipis | LULUS | Tidak ada logika baru. Tidak ada shim baru. |
| II. Tanpa Server Developer | TIDAK TERKAIT | Tidak ada perubahan transport. |
| III. Local-First | TIDAK TERKAIT | Tidak ada perubahan penyimpanan data. |
| IV. Enkripsi End-to-End | TIDAK TERKAIT | Tidak ada perubahan kripto. |
| V. Terbuka dan Dapat Diaudit | LULUS | Pemetaan per berkas tercatat. Git menyimpan 38 rename identik, jadi riwayat berkas mengikuti pemindahan. |
| VI. Test-First untuk Logika Inti | LULUS | Tidak ada logika inti baru. Seluruh uji Rust Inti lulus. |
| VII. Tanpa Rahasia di Repositori | LULUS | Pemindaian `opg-cli/src/main.rs` dan `opg-cli/Cargo.toml`: 0 blok private key, 0 path lokal absolut, 0 kredensial. |
| VIII. Kode Rapi dan Modular | LULUS | Pembagian modul Rust tidak berubah. |
| IX. Penanganan Galat Konsisten | TIDAK TERKAIT | Tidak ada perubahan kode Rust. |
| X. Kompatibilitas Terjaga | LULUS | Format wire, skema storage, JSON kebijakan, dan permukaan UniFFI tidak berubah. Rollback: `git revert 32be033`. |
| XI. Arsitektur Beku Tanpa Persetujuan | LULUS | Tidak ada perubahan arsitektur dasar. Spec 012 menjadi dasar pekerjaan. Deviasi proses di `32be033` dikoreksi lewat cabang dan pull request. |
| XII. Pemisahan Folder Berdasarkan Tanggung Jawab | LULUS | Tabel FolderTanggungJawab di `data-model.md` lulus. `opg-cli/` terlacak dengan peran CLI diagnostik (D-1). |
| XIII. Kebersihan Repositori | LULUS | 0 berkas sementara tercommit. Dokumen merek di `docs/brand/`, aset final di `assets/brand/`. |

Evaluasi gerbang: tidak ada pelanggaran yang tidak dibenarkan. Tidak ada butir terbuka.

## Struktur Proyek (setelah rencana selesai)

```text
open-parental-guard/
├── .github/workflows/      # CI: android, core (Rust Inti), rust (desktop)
├── android-agent/          # agen Android (Kotlin + shim native)
├── assets/
│   └── brand/pagari-saja/  # aset merek final: logo, ikon, potongan web
├── desktop-dashboard/      # dashboard Tauri + React
├── docs/
│   ├── brand/pagari-saja/  # dokumentasi merek (hanya .md)
│   └── decisions.md        # keputusan yang memikul beban
├── ios-agent/
│   ├── Pagari/             # proyek Swift
│   └── scripts/            # skrip bantuan build iOS
├── opg-cli/                # CLI diagnostik Rust Inti: info, pair-code, keygen
├── opg-core/               # inti Rust: kripto, pairing, policy, storage
├── opg-net/                # transport LAN/RP0 dan framing
├── remote/                 # shim Tailscale opsional
├── scripts/
│   ├── brand/              # alat audit aset merek (Python)
│   └── diagnostics/        # skrip diagnostik perangkat (bash)
└── specs/<nomor>-<fitur>/  # spec, plan, kontrak, quickstart, tasks
```

## Fase 0: Riset

Hasil: `specs/012-repo-folder-reorg/research.md`. Tujuh keputusan (D-1 sampai D-7). Semua butir "NEEDS CLARIFICATION" selesai. Maintainer memutuskan D-1 pada 2026-12-18.

## Fase 1: Desain dan Kontrak

Hasil:

- `specs/012-repo-folder-reorg/data-model.md`: tiga entitas (PetaPemindahan, FolderTanggungJawab, DaftarReferensi) dan 44 baris pemindahan.
- `specs/012-repo-folder-reorg/contracts/paths.md`: kontrak lokasi aset, perintah skrip, aturan isi folder, dan status CLI.
- `specs/012-repo-folder-reorg/quickstart.md`: tujuh skenario validasi.

## Pemeriksaan Ulang Konstitusi Setelah Desain

Tidak ada perubahan status. Desain tidak menambah permukaan publik.

## Urutan Pekerjaan Tersisa (untuk `tasks.md`)

1. **T001**: Commit artefak plan, `README.md`, dan `docs/decisions.md` pada cabang `012-repo-folder-reorg`.
2. **T002**: Verifikasi US1: Skenario 1 dan 2 dari `quickstart.md`.
3. **T003 sampai T007**: Verifikasi US2: Skenario 3 sampai 5 dari `quickstart.md`, lalu gerbang desktop, Android, dan iOS.
4. **T008 sampai T009**: Verifikasi US3: hapus folder lokal `opg/` setelah izin, lalu Skenario 6 dari `quickstart.md`.
5. **T010 sampai T012**: Catat deviasi proses di `docs/decisions.md`, buka pull request ke `main`, perbarui `memory/status.md`.

## Non-Goals

- Perubahan kode Rust, logika, atau dependensi.
- Pelacakan sumber `opg-cli` sudah diputuskan (D-1). Tidak ada non-goal di sini.
- Penulisan ulang riwayat `32be033`.
- Job CI baru untuk pemeriksaan tata letak.
- Pemindahan folder lokal yang diabaikan `.gitignore` (`memory/`, `handoff/`, `research/`, `docs/specs/`).
- Perubahan pada `specs/011-child-safety-controls/` atau cabang `012-remote-onboarding`.
- Penomoran ulang spec 012.
