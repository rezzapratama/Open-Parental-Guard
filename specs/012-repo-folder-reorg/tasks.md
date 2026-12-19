> Catatan historis: path non-merek adalah keadaan sebelum pemindahan. Referensi merek sudah dipetakan ke lokasi baru. Peta lama → baru: specs/PATH-HISTORY.md.

# Tasks: Repositori Rapi dan Modular (012)

**Input**: Design documents from `specs/012-repo-folder-reorg/`

**Prerequisites**: plan.md (required), spec.md (required for user stories), research.md, data-model.md, contracts/paths.md, quickstart.md

**Tests**: Spec 012 tidak meminta uji baru. Verifikasi memakai tujuh skenario di `specs/012-repo-folder-reorg/quickstart.md` dan gerbang yang sudah ada.

**Organization**: Tugas dikelompokkan menurut user story. Setiap story bisa diverifikasi sendiri.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Bisa dijalankan paralel (berkas berbeda, tanpa dependensi pada tugas yang belum selesai)
- **[Story]**: User story pemilik tugas (US1, US2, US3)
- Setiap tugas menyebut path yang tepat

## Baseline (sudah selesai sebelum tasks.md)

Jangan ulangi pekerjaan berikut:

- Commit `32be033` memindahkan 44 berkas dan memperbarui 12 berkas referensi. Peta lengkapnya ada di `specs/012-repo-folder-reorg/data-model.md`.
- Cabang `012-repo-folder-reorg` sudah dibuat dari `main`.
- `README.md` memuat tiga perintah CLI `opg-cli` dan baris status CLI. `opg-cli/` dilacak (keputusan D-1).
- Folder lokal `opg/` sudah dihapus.
- Keputusan D-1 sudah tercatat di `docs/decisions.md`.
- Artefak plan sudah ada: `plan.md`, `research.md`, `data-model.md`, `contracts/paths.md`, `quickstart.md`.

---

## Phase 1: Setup

**Purpose**: Menyimpan artefak plan dan perubahan README di cabang fitur

- [x] T001 Commit artefak plan, `README.md`, `docs/decisions.md`, `.gitignore`, `.github/workflows/core-ci.yml`, dan `opg-cli/` pada cabang `012-repo-folder-reorg`: `git add specs/012-repo-folder-reorg/ README.md docs/decisions.md .gitignore .github/workflows/core-ci.yml opg-cli/Cargo.toml opg-cli/Cargo.lock opg-cli/src/main.rs`, lalu `git commit -m "chore(repo): track opg-cli and add 012 plan artifacts"`. Jangan tambahkan `opg-cli/target/` atau `opg-cli/.DS_Store`.

**Checkpoint**: Seluruh artefak plan terlacak di cabang fitur.

---

## Phase 2: Foundational

**Purpose**: Prasyarat yang memblokir semua user story

Tidak ada tugas. Spec 012 tidak menambah kode, konfigurasi, atau dependensi.

---

## Phase 3: User Story 1 - Pemetaan Struktur Folder yang Terdokumentasi (Priority: P1) 🎯 MVP

**Goal**: Dokumen pemetaan mencakup seluruh berkas yang berpindah dan satu tanggung jawab per folder.

**Independent Test**: Skenario 1 dan Skenario 2 dari `quickstart.md` menghasilkan keluaran yang diharapkan.

### Implementation for User Story 1

- [x] T002 [P] [US1] Jalankan Skenario 1 dan Skenario 2 dari `specs/012-repo-folder-reorg/quickstart.md`. Hasil yang diharapkan: dua pemeriksaan isi folder tanpa keluaran; kedua hitungan mencetak `44`.

**Checkpoint**: Seluruh tugas US1 selesai. Peta pemindahan terbukti lengkap.

---

## Phase 4: User Story 2 - Berkas Berpindah Tanpa Mengubah Perilaku (Priority: P2)

**Goal**: Seluruh gerbang terdampak lulus dan skrip bantuan berjalan dari lokasi baru.

**Independent Test**: Skenario 3 sampai Skenario 5 dari `quickstart.md` lulus. Gerbang desktop, Android, dan iOS lulus.

### Implementation for User Story 2

- [x] T003 [P] [US2] Jalankan Skenario 3 dan Skenario 4 dari `specs/012-repo-folder-reorg/quickstart.md` (referensi path lama dan gerbang Rust Inti). Hasil yang diharapkan: Skenario 3 tanpa keluaran; `opg-core` 208 uji lulus; `opg-net` 12 uji lulus; 0 gagal.
- [x] T004 [P] [US2] Jalankan Skenario 5 dari `specs/012-repo-folder-reorg/quickstart.md` (skrip bantuan). Hasil yang diharapkan: 5 skrip lulus `bash -n`; audit SVG berakhir dengan kode keluar 0.
- [x] T005 [US2] Jalankan gerbang desktop: `cd desktop-dashboard/src-tauri && cargo test`. Jalankan setelah T003 selesai. Hasil yang diharapkan: 0 uji gagal.
- [x] T006 [US2] Jalankan gerbang Android: `cd android-agent && ./gradlew testDebugUnitTest`. Jalankan setelah T005 selesai. Hasil yang diharapkan: `BUILD SUCCESSFUL`.
- [x] T007 [US2] Jalankan gerbang iOS dari akar repo: `./ios-agent/scripts/build-core.sh`, `./ios-agent/scripts/select-core.sh macos`, lalu `cd ios-agent/Pagari && swift test`. Jalankan setelah T006 selesai. Hasil yang diharapkan: kedua skrip berjalan dari lokasi baru; 0 uji gagal.

**Checkpoint**: Seluruh tugas US2 selesai. Tidak ada perubahan perilaku.

---

## Phase 5: User Story 3 - Repositori Bersih dari Berkas Campuran (Priority: P3)

**Goal**: Akar repo bebas dari folder kosong dan berkas sementara.

**Independent Test**: Skenario 6 dan Skenario 7 dari `quickstart.md` menghasilkan keluaran yang diharapkan. Folder lokal `opg/` tidak ada.

### Implementation for User Story 3

- [x] T008 [P] [US3] Hapus folder lokal `opg/` setelah izin eksplisit pengguna. Periksa bahwa `ls -A opg` hanya menampilkan `.DS_Store`, lalu jalankan `rm -rf opg` dari akar repo. Hasil yang diharapkan: `ls -d opg` mencetak `No such file or directory`.
- [x] T009 [P] [US3] Jalankan Skenario 6 dan Skenario 7 dari `specs/012-repo-folder-reorg/quickstart.md` (kebersihan repositori dan CLI). Hasil yang diharapkan: tidak ada berkas sementara terlacak; tiga aturan pengabaian tercetak; README memuat perintah CLI; `cargo run --manifest-path opg-cli/Cargo.toml -- --help` mencetak `info`, `pair-code`, dan `keygen`.

**Checkpoint**: Seluruh tugas US3 selesai. Repositori hanya berisi kode sumber, tes, konfigurasi, dokumentasi final, dan aset final.

---

## Phase 6: Polish & Cross-Cutting Concerns

**Purpose**: Menutup deviasi proses dan menggabungkan pekerjaan

- [x] T010 [P] Tambahkan catatan deviasi proses ke `docs/decisions.md`: commit `32be033` masuk langsung ke `main` tanpa pull request; sisa pekerjaan spec 012 lewat pull request dari cabang `012-repo-folder-reorg`. Pakai format entri yang ada (tanggal, Why, Impact, Status).
- [x] T011 Buka pull request dari `012-repo-folder-reorg` ke `main`. Cantumkan hasil Skenario 1 sampai 7 dari `specs/012-repo-folder-reorg/quickstart.md` dan hasil gerbang T005 sampai T007.
- [x] T012 Perbarui `memory/status.md`: tandai spec 012 selesai dan catat tautan pull request.

---

## Dependencies & Execution Order

### Phase Dependencies

- **Phase 1 (Setup)**: Selesaikan lebih dahulu. Semua tugas lain bekerja di cabang yang sama.
- **Phase 2 (Foundational)**: Kosong. Tidak memblokir.
- **Phase 3 (US1)**: Mulai setelah Phase 1.
- **Phase 4 (US2)**: Mulai setelah Phase 1. Tidak bergantung pada US1.
- **Phase 5 (US3)**: Mulai setelah Phase 1. Tidak bergantung pada US1 atau US2. T008 memerlukan izin pengguna.
- **Phase 6 (Polish)**: T011 menunggu T002 sampai T009. T012 menunggu T011.

### User Story Dependencies

- **User Story 1 (P1)**: Mandiri. Hanya verifikasi dokumen.
- **User Story 2 (P2)**: Mandiri. Hanya verifikasi gerbang dan skrip.
- **User Story 3 (P3)**: Mandiri. T008 memerlukan izin eksplisit pengguna.

### Within Each User Story

- **US1**: T002 tunggal.
- **US2**: T003 lalu T005 lalu T006 lalu T007, berurutan. T004 bebas. Jangan jalankan `cargo` bersamaan dengan uji JVM (lihat `memory/FACTS.md`).
- **US3**: T008 dan T009 bebas.

### Parallel Opportunities

- T002, T003, T004, T008, T009, dan T010 bisa berjalan bersamaan setelah T001.
- T005, T006, dan T007 harus berurutan.

---

## Parallel Example

```bash
# Setelah T001, jalankan bersamaan:
Task: "T002 [P] [US1] Verifikasi Skenario 1 dan 2 dari quickstart.md"
Task: "T004 [P] [US2] Verifikasi Skenario 5 dari quickstart.md"
Task: "T009 [P] [US3] Verifikasi Skenario 6 dan 7 dari quickstart.md"
Task: "T010 [P] Catat deviasi proses di docs/decisions.md"

# Lalu berurutan:
Task: "T003 [US2] Verifikasi Skenario 3 dan 4 dari quickstart.md"
Task: "T005 [US2] Gerbang desktop"
Task: "T006 [US2] Gerbang Android"
Task: "T007 [US2] Gerbang iOS"
```

---

## Implementation Strategy

### MVP First (User Story 1 Only)

1. Selesaikan Phase 1: T001.
2. Verifikasi US1: T002.
3. **STOP dan VALIDASI**: Skenario 1 dan 2 menghasilkan keluaran yang diharapkan.

### Incremental Delivery

1. Commit artefak plan (T001).
2. Verifikasi US1 (T002).
3. Verifikasi US2 (T003 sampai T007).
4. Verifikasi US3 (T008, T009).
5. Tutup dengan pull request (T010 sampai T012).

---

## Notes

- **Izin penghapusan**: T008 menghapus folder lokal. Minta izin pengguna sebelum menjalankan `rm -rf opg`.
- **`opg-cli`**: Sumbernya terlacak (`Cargo.toml`, `Cargo.lock`, `src/main.rs`). Hanya `target/` dan `.DS_Store` yang diabaikan. Keputusan D-1 ada di `specs/012-repo-folder-reorg/research.md` dan `docs/decisions.md`.
- **Gerbang berat**: T007 membangun `opg-core` untuk tiga target. Butuh waktu dan jaringan untuk `rustup target add`.
- **Batas lingkup**: Jangan ubah kode Rust, dependensi, format wire, skema storage, atau permukaan UniFFI.

---

## Phase 7: Convergence

- [x] T013 Perbaiki path arsip statis di `ios-agent/Pagari/README.md:23` menjadi `../opg-core/target/...` agar cocok dengan `cd ios-agent` di blok sebelumnya per FR-007 (partial)
