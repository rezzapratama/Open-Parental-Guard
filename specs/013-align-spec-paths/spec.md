# Feature Specification: Penyelarasan Spesifikasi dengan Struktur Folder Terbaru

**Feature Branch**: `013-align-spec-paths`

**Created**: 2026-12-19

**Status**: Draft

**Input**: User description: "Sesuaikan dan selaraskan spesifikasi proyek yang sudah ada di repo ini dengan perubahan struktur folder terbaru."

## Clarifications

### Session 2026-12-19

- Q: Catatan historis dipasang di berkas mana? → A: Semua Markdown di specs/001-012 yang memuat path lama.
- Q: Bagaimana bentuk catatan historis? → A: Blockquote satu baris.
- Q: Bagaimana aturan penggantian referensi merek? → A: docs/branding/ → docs/brand/. branding/ → assets/brand/ jika ada, lalu final/. Tanpa target: tandai dihapus.
- Q: Konflik peta 012 dengan 0 referensi merek? → A: Ganti semua referensi merek. Peta boleh berubah.
- Q: Referensi merek berbentuk pola? → A: Hapus.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Path aktif dapat dipercaya (Priority: P1)

Kontributor membuka spec dan ingin tahu di mana berkas berada.
Ia menemukan catatan historis yang menunjuk peta path lama ke baru.

**Why this priority**: Tanpa ini, spec lama menyesatkan pembaca baru.

**Independent Test**: Buka tiga spec berbeda. Setiap path lama harus
punya catatan yang menunjuk peta.

**Acceptance Scenarios**:

1. **Given** spec memuat path lama, **When** dibuka, **Then** ada
   catatan di bagian awal yang menunjuk `specs/PATH-HISTORY.md`.
2. **Given** peta dibuka, **Then** setiap prefix lama punya tujuan
   baru atau status dihapus.

---

### User Story 2 - Sejarah keputusan tidak hilang (Priority: P2)

Maintainer membaca spec 012 dan melihat peta pemindahan asli tetap utuh.

**Why this priority**: Peta itu bukti keputusan, bukan dokumentasi aktif.

**Independent Test**: Bandingkan tabel peta spec 012 sebelum dan
sesudah. Jumlah baris berubah harus 0.

**Acceptance Scenarios**:

1. **Given** spec 012, **When** dibaca, **Then** tabel pemindahan
   lama hanya berubah pada referensi merek.
2. **Given** catatan di atasnya, **Then** dijelaskan bahwa peta itu
   keadaan sebelum pemindahan.

---

### User Story 3 - Tautan merek tidak mati (Priority: P3)

Pembaca mengikuti referensi `branding/` dan menemukan aset di
`assets/brand/`.

**Why this priority**: Folder lama sudah dihapus. Tautan mati
mengganggu penelusuran.

**Independent Test**: Ambil semua referensi merek. Setiap target
pengganti harus ada di filesystem.

**Acceptance Scenarios**:

1. **Given** referensi `branding/`, **When** diperbarui,
   **Then** target `assets/brand/` ada.
2. **Given** target setara tidak ada, **Then** referensi ditandai
   dihapus, bukan ditulis sebagai tautan palsu.

### Edge Cases

- Path lama tanpa pengganti yang setara.
- Referensi `docs/branding/` berbeda dari `branding/` di akar.
- Nama modul tanpa garis miring, seperti `opg-core`, bukan path.
- Path di dalam code block tetap diberi catatan, bukan diubah.
- Dua berkas memakai path sama dengan makna berbeda.
- Referensi di luar `specs/` tidak termasuk lingkup.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Spec 001 sampai 012 MUST NOT menulis ulang path lama,
  kecuali referensi merek.
- **FR-002**: Setiap berkas spec yang memuat path lama MUST punya
  catatan historis di bagian awal.
- **FR-003**: Catatan MUST menunjuk `specs/PATH-HISTORY.md`.
- **FR-004**: Peta path MUST memuat semua prefix lama yang ditemukan
  dan tujuannya.
- **FR-005**: Spec 012 MUST mempertahankan struktur tabel peta.
  Hanya referensi merek yang boleh berubah.
- **FR-006**: Referensi `branding/` di `specs/001-012` MUST diganti
  ke target setara di `assets/brand/` atau `docs/brand/`.
- **FR-007**: Setiap target pengganti merek MUST diverifikasi ada
  sebelum ditulis.
- **FR-008**: Nama modul tanpa garis miring MUST NOT diubah.
- **FR-009**: Makna requirement, acceptance scenario, dan keputusan
  MUST NOT berubah.
- **FR-010**: Tidak ada perubahan pada kode, CI, atau konfigurasi build.
- **FR-011**: Draf di `local/notes/drafts/` di luar lingkup.
- **FR-012**: Hasil MUST lolos audit docs-governance tanpa error.
- **FR-013**: Catatan historis MUST berbentuk blockquote satu baris
  di baris pertama konten. Untuk berkas berfrontmatter YAML, catatan
  diletakkan setelah blok frontmatter.
- **FR-014**: Penggantian merek MUST mengikuti urutan: `docs/branding/`
  → `docs/brand/`; `branding/` → `assets/brand/` bila target ada;
  lalu `assets/brand/pagari-saja/final/`; bila tidak ada, referensi
  MUST ditandai dihapus.
- **FR-015**: Referensi merek berbentuk pola wildcard MUST dihapus.

### Key Entities

- **Entri peta path**: Prefix lama, tujuan baru, dan status
  (dipindah atau dihapus).
- **Catatan historis**: Penanda satu baris di awal berkas spec.
- **Berkas spec**: Dokumen Markdown resmi di `specs/`.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: 42 berkas spec dengan referensi path diperiksa 100%.
- **SC-002**: 0 referensi `branding/` tersisa di `specs/001-012`.
- **SC-003**: 100% target pengganti merek ada di filesystem.
- **SC-004**: Baris non-merek di peta spec 012 tidak berubah.
  Target: 0 baris non-merek berubah.
- **SC-005**: 0 berkas di `code/` atau `.github/` berubah dalam diff.
- **SC-006**: Audit docs-governance melaporkan 0 error.
- **SC-007**: Setiap prefix hasil pencarian ada di `PATH-HISTORY.md`.
  Target: 0 prefix tak terpetakan.

## Assumptions

- Catatan historis satu baris cukup untuk setiap berkas.
- Berkas berfrontmatter YAML menerima catatan setelah blok frontmatter.
- Path di code block ikut diberi catatan, bukan diubah.
- `docs/decisions.md` hanya diubah bila ada keputusan baru.
- `branding/` hanya diganti jika target setara ada.
- Spec 013 sendiri bukan berkas historis.
