# Tasks: Branding Pagari Saja

**Input**: Design documents from `/specs/001-branding-pagari-saja/`

**Prerequisites**: plan.md, spec.md, research.md, quickstart.md

**Tests**: Tidak ada tugas uji terpisah. Verifikasi memakai audit SVG, render ukuran, dan hitung kontras.

**Organization**: Tugas dikelompokkan per user story. Spesifikasi ini retrospektif: T001-T034 sudah selesai.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Bisa jalan paralel.
- **[Story]**: US1, US2, US3, US4.
- Path lengkap disertakan.

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Siapkan folder spec dan brief.

- [x] T001 Buat feature directory `specs/001-branding-pagari-saja/` dengan `create-new-feature.sh`
- [x] T002 Tulis brief, batasan, dan kriteria sukses di `specs/001-branding-pagari-saja/spec.md`

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Arah visual dan palet harus tetap sebelum aset dibuat.

- [x] T003 Tetapkan arah "bunga tumbuh di balik pagar" di `specs/001-branding-pagari-saja/research.md`
- [x] T004 Eksplorasi konsep dan pilih Pagar Tumbuh
- [x] T005 Tetapkan palet Taman dan fallback satu warna di `specs/001-branding-pagari-saja/research.md`

**Checkpoint**: Arah dan palet selesai.

---

## Phase 3: User Story 1 - Mengenali merek (Priority: P1) 🎯 MVP

**Goal**: Simbol final yang terbaca dari 16 px sampai besar.

**Independent Test**: Render 16, 32, dan 512 px; cek jumlah komponen dan kontras.

- [x] T006 [US1] Simpan master hitam di `docs/branding/pagari-saja/pagari-saja-symbol.svg`
- [x] T007 [P] [US1] Buat potongan 16 px di `docs/branding/pagari-saja/pagari-saja-symbol-small.svg`
- [x] T008 [P] [US1] Buat versi reversed di `docs/branding/pagari-saja/pagari-saja-symbol-reversed.svg`
- [x] T009 [US1] Audit SVG dan render 16/32/512 px
- [x] T010 [US1] Pastikan 16 px tetap satu komponen

**Checkpoint**: Simbol final dan varian ukuran siap.

---

## Phase 4: User Story 2 - Memasang aset tanpa domain (Priority: P1)

**Goal**: Ikon dan manifest bekerja dengan path relatif.

**Independent Test**: Buka halaman lokal dengan `head-snippet-relative.html`.

- [x] T011 [US2] Buat favicon satu warna dan app icon berwarna di `docs/branding/pagari-saja/web/`
- [x] T012 [P] [US2] Tulis `docs/branding/pagari-saja/web/site.webmanifest` dengan path relatif dan `start_url: "."`
- [x] T013 [P] [US2] Tulis `docs/branding/pagari-saja/web/head-snippet-relative.html`
- [x] T014 [US2] Verifikasi dimensi 16, 32, 48, 180, 192, dan 512 px

**Checkpoint**: Aset web bisa dipasang tanpa domain.

---

## Phase 5: User Story 3 - Konsistensi merek (Priority: P2)

**Goal**: Panduan singkat yang mencegah pemakaian salah.

**Independent Test**: Kontributor memilih varian benar hanya dari panduan.

- [x] T015 [P] [US3] Tulis `docs/branding/pagari-saja/panduan-merek.md`
- [x] T016 [P] [US3] Tambah tabel palet dan kontras
- [x] T017 [P] [US3] Tambah aturan ruang kosong, ukuran minimum, latar, dan larangan
- [x] T018 [US3] Tambah daftar aset final

**Checkpoint**: Panduan lengkap.

---

## Phase 6: User Story 4 - Pratinjau tautan dan data terstruktur (Priority: P3)

**Goal**: Metadata siap setelah domain ada.

**Independent Test**: Isi `SITE_URL`, lalu validasi OG dan JSON-LD.

- [x] T019 [P] [US4] Buat `docs/branding/pagari-saja/web/og-taman.png` dan SVG sumbernya
- [x] T020 [P] [US4] Tulis `docs/branding/pagari-saja/web/head-seo-snippet.html`
- [x] T021 [P] [US4] Tulis `docs/branding/pagari-saja/web/organization.jsonld.example`
- [ ] T022 [US4] Isi `SITE_URL` setelah domain tersedia
- [ ] T023 [US4] Validasi OG dan JSON-LD setelah domain tersedia

**Checkpoint**: Metadata lokal siap; publikasi menunggu domain.

---

## Phase 7: Polish & Cross-Cutting Concerns

- [x] T024 Pindai rahasia di `docs/branding/pagari-saja/`
- [x] T025 Commit aset final sebagai `85df3f3`
- [x] T026 Bersihkan file non-final dan buat cadangan `pagari-saja-backup-2026-12-15.tar.gz`
- [ ] T027 Push commit branding yang tertunda
- [ ] T028 Unggah aset web ke root situs
- [ ] T029 Jalankan `quickstart.md` di lingkungan nyata

---

## Phase 8: Pembaruan identitas (2026-12-16)

- [x] T030 [US1] Terapkan palet aksesibel #B83E30 dan #5E8A45 pada simbol, app icon, maskable, dan OG
- [x] T031 [US1] Buat lockup nama Baloo 2 SemiBold di `final/lockups/`
- [x] T032 [US2] Pasang lockup di README dengan alt text "Pagari Saja"
- [x] T033 [US3] Tulis catatan kontras di `final/lockups/kontras-wcag.md`
- [x] T034 [US2] Sinkronkan aset ke `docs/branding/pagari-saja/` dan commit `4f9432b`

**Catatan**: Commit `4f9432b` berada di branch `004-location-geofence-sos` dan belum di-push.

---

## Dependencies & Execution Order

### Phase Dependencies

- Setup: tanpa dependensi.
- Foundational: setelah Setup; memblokir semua user story.
- US1 dan US2: P1, bisa paralel setelah Foundational.
- US3: P2, setelah US1 stabil.
- US4: P3, setelah US2 dan domain tersedia.
- Polish: setelah semua story yang diinginkan selesai.

### User Story Dependencies

- **US1 (P1)**: tidak bergantung pada story lain.
- **US2 (P1)**: butuh aset dari US1.
- **US3 (P2)**: butuh hasil US1 dan US2.
- **US4 (P3)**: butuh US2; sebagian butuh domain.

### Parallel Opportunities

- T007 dan T008 bisa paralel.
- T012 dan T013 bisa paralel.
- T015, T016, dan T017 bisa paralel.
- T019, T020, dan T021 bisa paralel.

---

## Implementation Strategy

### MVP First

1. Selesaikan US1.
2. Validasi 16 px.
3. Lanjut ke US2.

### Incremental Delivery

1. US1 → simbol.
2. US2 → aset web.
3. US3 → panduan.
4. US4 → metadata setelah domain.

---

## Notes

- `[P]` berarti file berbeda dan tanpa dependensi.
- Commit per kelompok logis.
- Jangan push tanpa perintah eksplisit.
- T022 dan T023 tetap terbuka sampai domain ada.
