# Feature Specification: Katalog Aplikasi dan Blokir per Kategori

**Feature Branch**: `009-app-catalog`

**Created**: 2026-12-16

**Status**: In progress; validasi emulator tertunda

**Input**: User description: "Klasifikasi domain ke aplikasi dan kategori, lalu blokir aplikasi atau kategori dari dashboard Pagari Saja."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Blokir satu aplikasi (Priority: P1)

Orang tua memilih "TikTok" di daftar aplikasi dashboard. Setelah ponsel anak menyegarkan aturan, semua domain TikTok dan subdomainnya diblokir. Domain lain tetap terbuka.

**Why this priority**: Ini nilai inti. Satu pilihan menggantikan banyak entri domain manual.

**Independent Test**: Pilih TikTok, segarkan aturan di emulator, buka domain TikTok di browser. Pastikan gagal. Buka domain lain. Pastikan berhasil.

**Acceptance Scenarios**:

1. **Given** katalog berisi TikTok dengan domain `tiktok.com`, **When** orang tua memblokir TikTok, **Then** `/rules` memuat `tiktok.com` di `blocked_domains`.
2. **Given** TikTok diblokir, **When** anak membuka `www.tiktok.com`, **Then** koneksi ditolak.
3. **Given** TikTok diblokir, **When** anak membuka `not-tiktok.com`, **Then** koneksi tetap terbuka.

---

### User Story 2 - Blokir satu kategori (Priority: P2)

Orang tua memblokir kategori "Games". Semua aplikasi dalam kategori itu ikut diblokir. Orang tua dapat melihat aplikasi mana yang termasuk.

**Why this priority**: Kategori mempercepat pekerjaan untuk anak yang bermain beberapa game.

**Independent Test**: Blokir kategori `games`, lalu periksa `/rules` memuat gabungan domain semua aplikasi kategori itu.

**Acceptance Scenarios**:

1. **Given** tiga aplikasi kategori `games`, **When** orang tua memblokir kategori itu, **Then** gabungan domain ketiganya masuk payload.
2. **Given** kategori diblokir, **When** satu aplikasi di dalamnya juga diblokir, **Then** tidak ada domain duplikat.
3. **Given** aplikasi dipindah ke kategori lain saat import, **When** aturan disegarkan, **Then** hasil mengikuti katalog baru.

---

### User Story 3 - Aplikasi kustom dan impor (Priority: P3)

Orang tua menambah aplikasi sendiri, misalnya "Les Online", dengan beberapa domain. Ia juga dapat mengekspor dan mengimpor katalog JSON antar perangkat.

**Why this priority**: Katalog bawaan tidak menutup semua kebutuhan.

**Independent Test**: Tambah aplikasi kustom dengan dua domain, blokir, lalu ekspor dan impor ke perangkat atau sesi dashboard lain. Hasil daftar sama.

**Acceptance Scenarios**:

1. **Given** aplikasi kustom valid, **When** disimpan, **Then** aplikasi muncul di daftar dan dapat diblokir.
2. **Given** berkas katalog yang diekspor, **When** diimpor kembali, **Then** entri identik dan tidak ada duplikat ID.
3. **Given** berkas katalog rusak, **When** diimpor, **Then** seluruh import ditolak dan katalog lama tidak berubah.

---

### Edge Cases

- Dua aplikasi berbagi domain. Domain paling spesifik menang. Seri diselesaikan dengan ID aplikasi leksikografis.
- Domain berisi `www.`, skema, path, atau port. Normalisasi berlaku sebelum simpan dan cocok.
- Domain IP literal, kosong, atau karakter non-ASCII. Ditolak dengan pesan jelas. IDN harus bentuk punycode.
- Aplikasi tanpa domain. Ditolak saat simpan.
- ID aplikasi duplikat. Import ditolak penuh.
- Katalog bawaan tidak tersedia. Dashboard memakai katalog kosong dan tetap berjalan.
- Pilihan blokir merujuk ID yang sudah tidak ada. ID diabaikan dan dilaporkan di UI.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Sistem MUST menyimpan aplikasi sebagai `{id, name, category, domains}`. `id` unik, huruf kecil `[a-z0-9-]`, maks 64 karakter. `name` tidak kosong, maks 64 karakter.
- **FR-002**: `category` MUST salah satu dari `social`, `video`, `games`, `messaging`, `education`, `other`.
- **FR-003**: Sistem MUST menormalisasi setiap domain dengan `normalize_domain`. Sistem MUST menolak domain tidak valid saat simpan dan import.
- **FR-004**: Sistem MUST mencocokkan host ke aplikasi dengan aturan suffix domain. Host sama atau berakhiran `.domain` dianggap cocok. Domain terpanjang menang.
- **FR-005**: Sistem MUST memperluas `blocked_apps` dan `blocked_categories` menjadi himpunan domain unik saat menyusun payload `/rules`.
- **FR-006**: Sistem MUST menggabungkan hasil perluasan dengan `blocked_domains` manual. Tidak ada duplikat. Urutan deterministik, terurut.
- **FR-007**: Sistem MUST mempertahankan pilihan mentah `blocked_apps` dan `blocked_categories` di penyimpanan dashboard agar UI dapat menampilkannya kembali.
- **FR-008**: Dashboard MUST menyediakan daftar aplikasi, toggle blokir per aplikasi, toggle per kategori, form aplikasi kustom, pratinjau domain, ekspor, dan impor JSON. Import MUST mengganti katalog kustom. Katalog bawaan MUST tetap. ID duplikat, baik di dalam berkas maupun dengan katalog bawaan, MUST menolak seluruh berkas. Versi skema yang tidak dikenal MUST ditolak.
- **FR-009**: Dashboard MUST menampilkan label aplikasi dan kategori pada riwayat domain. Domain tanpa kecocokan ditampilkan apa adanya.
- **FR-010**: Katalog bawaan MUST tertanam di `opg-core` dan MUST berisi minimal 20 aplikasi.
- **FR-011**: Batas katalog: maks 500 aplikasi, 200 domain per aplikasi, 2 MiB untuk satu berkas katalog yang diimpor. Import yang melewati batas ditolak penuh.
- **FR-012**: Sistem MUST tetap menerima payload `/rules` lama tanpa kunci baru. Wire agen tidak berubah.
- **FR-013**: Sistem MUST tidak mengunduh katalog dari jaringan. Import hanya dari berkas lokal.
- **FR-014**: `PolicyEngine` MUST memakai matcher terkompilasi. Matcher MUST memeriksa host dan setiap sufiks label, bukan seluruh daftar.

### Key Entities

- **AppCatalogEntry**: Aplikasi dalam katalog. Atribut: `id`, `name`, `category`, `domains`.
- **AppCatalog**: Kumpulan entri bawaan dan kustom. Atribut: `version`, `entries`.
- **AppSelection**: Pilihan orang tua. Atribut: `blocked_apps`, `blocked_categories`.
- **DomainMatch**: Hasil pencocokan. Atribut: `host`, `app_id`, `category`, `matched_domain`.

## Success Criteria *(measurable, technology-agnostic)*

- **SC-001**: Blokir TikTok membuat `www.tiktok.com` gagal dan `example.org` terbuka di emulator.
- **SC-002**: Blokir kategori `games` menambahkan domain semua aplikasi kategori itu dalam satu payload.
- **SC-003**: Aplikasi kustom dua domain dapat dibuat, diblokir, diekspor, dan diimpor tanpa kehilangan data.
- **SC-004**: Payload `/rules` lama tetap diterima 100 persen oleh versi baru.
- **SC-005**: 10.000 pemeriksaan domain dengan 200 aplikasi selesai di bawah 200 ms di mesin pengembang.
- **SC-006**: Import berkas rusak tidak mengubah katalog lama.

## Assumptions

- Atribusi koneksi ke paket Android (UID) bukan bagian 009.
- Filter sintaks daftar eksternal adalah 010.
- Allowlist web menyusul setelah katalog.
- Pengguna memahami istilah "aplikasi" sebagai kelompok domain, bukan paket Android.
