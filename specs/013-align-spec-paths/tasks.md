# Tasks: Penyelarasan Spesifikasi dengan Struktur Folder Terbaru

**Input**: Design documents from `specs/013-align-spec-paths/`

**Prerequisites**: `plan.md`, `spec.md`, `research.md`, `data-model.md`, `contracts/`

**Tests**: Validasi diminta oleh pengguna. Tidak ada TDD kode. Tugas verifikasi memakai `quickstart.md`.

**Organization**: Tugas dikelompokkan per user story. Spec `001-012` tidak ditulis ulang. Path lama hanya dianotasi.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Dapat berjalan paralel pada berkas berbeda.
- **[Story]**: US1, US2, atau US3.

## Path Conventions

- Semua perubahan di `specs/`.
- Peta bersama: `specs/PATH-HISTORY.md`.
- Kontrak: `specs/013-align-spec-paths/contracts/path-history.md`.

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Siapkan peta dan baseline.

- [X] T001 Buat `specs/PATH-HISTORY.md` dengan 12 entri sesuai `specs/013-align-spec-paths/contracts/path-history.md`.
- [X] T002 [P] Jalankan inventaris grep pada `specs/001-012` dan pastikan hasilnya 42 berkas serta 12 prefix yang sama dengan `specs/PATH-HISTORY.md`.
- [X] T003 [P] Catat baseline: `git diff --stat -- code .github` kosong dan `git show HEAD:specs/012-repo-folder-reorg/spec.md` disimpan sebagai pembanding.

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Validasi dasar sebelum anotasi.

**⚠️ CRITICAL**: Selesaikan sebelum tugas user story.

- [X] T004 Validasi setiap prefix di `specs/PATH-HISTORY.md` unik dan berstatus `dipindah` atau `dihapus`.
- [X] T005 Daftar setiap target merek yang lolos `test -e` di `specs/` sebelum penggantian. Target gagal dicatat untuk ditandai dihapus.

**Checkpoint**: Peta dan target merek terverifikasi.

---

## Phase 3: User Story 1 - Path aktif dapat dipercaya (Priority: P1) 🎯 MVP

**Goal**: Setiap berkas `specs/001-011` dengan path lama punya satu catatan historis.

**Independent Test**: Buka tiga spec berbeda. Setiap path lama punya catatan yang menunjuk `specs/PATH-HISTORY.md`.

- [X] T006 [P] [US1] Tambah catatan historis di baris pertama setiap Markdown `specs/001-*` sampai `specs/005-*` yang memuat path lama.
- [X] T007 [P] [US1] Tambah catatan historis di baris pertama setiap Markdown `specs/006-*`, `specs/009-*`, `specs/010-*`, dan `specs/011-*` yang memuat path lama.
- [X] T008 [US1] Verifikasi setiap berkas berpath lama di `specs/001-011` punya tepat satu baris `> Catatan historis:`.
- [X] T009 [US1] Periksa tiga berkas acak: teks catatan benar dan berada di baris pertama.

**Checkpoint**: US1 selesai dan dapat diverifikasi sendiri.

---

## Phase 4: User Story 2 - Sejarah keputusan tidak hilang (Priority: P2)

**Goal**: Spec 012 memakai catatan khusus. Tabel peta asli tidak berubah.

**Independent Test**: Diff `specs/012-repo-folder-reorg` hanya menambah baris catatan.

- [X] T010 [US2] Tambah catatan khusus di baris pertama setiap Markdown `specs/012-repo-folder-reorg/` yang memuat path lama.
- [X] T011 [US2] Pastikan semua prefix dari `specs/012-repo-folder-reorg/` ada di `specs/PATH-HISTORY.md`.
- [X] T012 [US2] Jalankan `git diff -U0 -- specs/012-repo-folder-reorg` dan pastikan hanya catatan serta referensi merek yang berubah.

**Checkpoint**: Peta 012 utuh. Bukti sejarah terjaga.

---

## Phase 5: User Story 3 - Tautan merek tidak mati (Priority: P3)

**Goal**: Tidak ada referensi `branding/`. Semua target baru ada.

**Independent Test**: Grep `branding/` kosong. Semua target pengganti lolos `test -e`.

- [X] T013 [P] [US3] Ganti referensi merek di `specs/001-*` sampai `specs/006-*` sesuai urutan kontrak.
- [X] T014 [P] [US3] Ganti referensi merek di `specs/009-*` sampai `specs/011-*` sesuai urutan kontrak.
- [X] T015 [P] [US3] Ganti referensi merek di `specs/012-repo-folder-reorg/` sesuai urutan kontrak.
- [X] T016 [US3] Verifikasi `grep -rn 'branding/' specs/001-* specs/002-* specs/003-* specs/004-* specs/005-* specs/006-* specs/009-* specs/010-* specs/011-* specs/012-* --include='*.md'` kosong dan setiap target baru ada.

**Checkpoint**: Semua tautan merek valid.

---

## Phase 6: Polish & Cross-Cutting Concerns

**Purpose**: Bukti akhir dan penutupan.

- [X] T017 [P] Jalankan skenario 1 dan 2 dari `specs/013-align-spec-paths/quickstart.md`.
- [X] T018 [P] Jalankan skenario 3 dan 4 dari `specs/013-align-spec-paths/quickstart.md`.
- [X] T019 Jalankan skenario 5 dan 6: audit docs-governance tanpa error, `git diff --stat -- code .github` kosong.
- [X] T020 Tambah entri keputusan di `docs/decisions.md`.
- [X] T021 Commit perubahan `specs/` dan `docs/decisions.md`, lalu buka PR.

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: Tanpa dependensi.
- **Foundational (Phase 2)**: Butuh T001.
- **US1 (Phase 3)**: Butuh Phase 2.
- **US2 (Phase 4)**: Butuh Phase 2.
- **US3 (Phase 5)**: Butuh Phase 2.
- **Polish (Phase 6)**: Butuh US1, US2, dan US3.

### User Story Dependencies

- **US1 (P1)**: Independen.
- **US2 (P2)**: Independen dari US1. Memakai peta yang sama.
- **US3 (P3)**: Independen dari US1 dan US2.

### Within Each User Story

- Anotasi sebelum verifikasi.
- Penggantian merek sebelum pemeriksaan target.
- Story selesai sebelum Polish.

### Parallel Opportunities

- T002 dan T003.
- T006 dan T007 pada folder berbeda.
- T013, T014, dan T015 pada berkas berbeda.
- T017 dan T018.

---

## Parallel Example: User Story 1

```text
Task: "Tambah catatan historis di specs/001-* sampai specs/005-*"
Task: "Tambah catatan historis di specs/006-*, 009-*, 010-*, 011-*"
```

## Parallel Example: User Story 3

```text
Task: "Ganti referensi merek di specs/001-* sampai specs/006-*"
Task: "Ganti referensi merek di specs/009-* sampai specs/011-*"
Task: "Ganti referensi merek di specs/012-repo-folder-reorg/"
```

---

## Implementation Strategy

### MVP First (User Story 1 Only)

1. Selesaikan Setup dan Foundational.
2. Kerjakan US1.
3. Jalankan skenario quickstart yang relevan.
4. Berhenti dan validasi.

### Incremental Delivery

1. Setup + Foundational.
2. US1 → validasi.
3. US2 → validasi.
4. US3 → validasi.
5. Polish.

---

## Notes

- Tugas di `specs/001-012/tasks.md` adalah catatan historis. Tidak ditulis ulang.
- Semua tugas hanya menyentuh Markdown di `specs/` dan `docs/decisions.md`.
- Tidak ada perubahan kode, import, atau konfigurasi build.
