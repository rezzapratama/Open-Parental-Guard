# Feature Specification: Branding Pagari Saja

**Feature Branch**: `001-branding-pagari-saja`

**Created**: 2026-12-15

**Status**: Implemented (publikasi metadata menunggu domain)

**Input**: User description: "Branding Pagari Saja: simbol Pagar Tumbuh, palet Taman, ikon web, dan panduan merek"

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Mengenali merek dalam sekejap (Priority: P1)

Orang tua melihat simbol Pagari Saja di tab browser atau layar ponsel. Mereka harus mengenalinya tanpa membaca teks.

**Why this priority**: Simbol adalah satu-satunya identitas visual saat ini. Tidak ada wordmark.

**Independent Test**: Tampilkan simbol pada 16, 32, dan 48 px. Semua tetap satu bentuk utuh.

**Acceptance Scenarios**:

1. **Given** simbol 16 px, **When** dilihat di tab browser, **Then** bentuk tetap terbaca dan tidak pecah.
2. **Given** latar krem, **When** simbol berwarna ditampilkan, **Then** kelopak, daun, dan pagar tetap terbedakan.
3. **Given** latar gelap, **When** versi reversed dipakai, **Then** semua bagian tetap terlihat.

---

### User Story 2 - Memasang aset tanpa domain (Priority: P1)

Pengelola situs ingin memasang ikon dan manifest sekarang. Domain belum dibeli.

**Why this priority**: Aset web tidak boleh menunggu keputusan domain.

**Independent Test**: Pasang snippet relatif di halaman lokal. Semua ikon termuat.

**Acceptance Scenarios**:

1. **Given** situs tanpa domain, **When** `head-snippet-relative.html` dipasang, **Then** favicon, apple touch icon, dan manifest termuat dengan path relatif.
2. **Given** deploy di subfolder, **When** manifest dibaca, **Then** `start_url` dan `scope` tetap benar.
3. **Given** layar 16 px, **When** favicon tampil, **Then** versi satu warna yang dipakai.

---

### User Story 3 - Menjaga konsistensi merek (Priority: P2)

Kontributor membuka paket merek. Mereka perlu aturan singkat sebelum memakai atau mengubah simbol.

**Why this priority**: Aset akan dipakai banyak orang dan banyak medium.

**Independent Test**: Kontributor baru dapat memilih varian yang benar dari panduan saja.

**Acceptance Scenarios**:

1. **Given** panduan merek, **When** kontributor mencari warna, **Then** semua HEX dan perannya tertulis.
2. **Given** ukuran kecil, **When** kontributor memilih aset, **Then** panduan menunjuk potongan 16 px.
3. **Given** latar gelap, **When** kontributor memilih aset, **Then** panduan menunjuk versi reversed.

---

### User Story 4 - Pratinjau tautan dan data terstruktur (Priority: P3)

Pemilik situs ingin tautan tampil rapi di media sosial dan mesin pencari. Domain belum ada.

**Why this priority**: Membutuhkan URL absolut, jadi ditunda sampai domain tersedia.

**Independent Test**: Isi `SITE_URL`, lalu validasi metadata dan JSON-LD.

**Acceptance Scenarios**:

1. **Given** `SITE_URL` terisi, **When** halaman dibagikan, **Then** OG image 1200x630 tampil.
2. **Given** JSON-LD terpasang, **When** diuji di validator, **Then** tidak ada error.
3. **Given** domain belum ada, **When** snippet relatif dipakai, **Then** tidak ada URL absolut yang rusak.

### Edge Cases

- Latar gelap: pakai versi reversed.
- Ukuran 16 px: pakai potongan kecil satu warna.
- Cetak satu warna: pakai master hitam.
- Crop maskable: konten harus di zona aman.
- Deploy subfolder: path manifest harus relatif.
- Domain belum ada: `SITE_URL` tetap placeholder.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Simbol MUST memakai ide bunga tumbuh di balik pagar.
- **FR-002**: Simbol MUST tanpa gradien, bayangan, glow, atau teks.
- **FR-003**: Simbol MUST tetap satu komponen pada 16 px dengan potongan kecil.
- **FR-004**: Palet final MUST memakai Taman aksesibel: #1F6B45, #5E8A45, #B83E30, #F6C453, latar #F7F2E8. Teks wordmark memakai #111111 dan #D01717.
- **FR-005**: Paket MUST menyediakan versi hitam, reversed, dan berwarna.
- **FR-006**: Paket MUST menyediakan favicon.ico, favicon.svg, apple touch icon, 192 px, 512 px, dan maskable 512 px.
- **FR-007**: Manifest MUST memakai path relatif dan `start_url: "."`.
- **FR-008**: Snippet relatif MUST bekerja tanpa domain.
- **FR-009**: OG image MUST 1200x630 dan memakai simbol final.
- **FR-010**: JSON-LD MUST memakai `Organization` dan properti `logo` dengan placeholder `SITE_URL`.
- **FR-011**: Panduan MUST memuat palet, ruang kosong, ukuran minimum, latar yang disetujui, larangan, dan daftar aset.
- **FR-012**: Semua aset MUST bebas token, kunci, atau data rahasia.
- **FR-013**: Nama file MUST deskriptif dan konsisten.
- **FR-014**: Ikon maskable MUST menempatkan konten di zona aman.
- **FR-015**: Lockup nama MUST memakai Baloo 2 SemiBold yang sudah di-outline.
- **FR-016**: README MUST menampilkan lockup dengan alt text deskriptif.
- **FR-017**: Teks wordmark MUST lolos kontras minimal 4,5:1 terhadap latar.

### Key Entities

- **Aset merek**: file SVG atau PNG dengan peran, ukuran, dan varian warna.
- **Palet**: kumpulan warna dengan nama, HEX, dan peran.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Simbol 16 px tetap satu komponen pada render uji.
- **SC-002**: Tiga SVG final mendapat skor audit minimal 99.
- **SC-003**: Setiap ikon memiliki dimensi persis: 16, 32, 48, 180, 192, dan 512 px.
- **SC-004**: Kontras kelopak ke latar minimal 3:1; kontras pagar dan teks wordmark minimal 4,5:1.
- **SC-005**: Pemindaian rahasia menghasilkan nol temuan.
- **SC-006**: Panduan memuat semua bagian pada FR-011.
- **SC-007**: Snippet relatif memuat nol URL absolut.

## Assumptions

- Hanya simbol; wordmark belum ada.
- Domain belum tersedia.
- Format keluaran SVG dan PNG.
- Tidak ada kebutuhan cetak fisik pada tahap ini.
