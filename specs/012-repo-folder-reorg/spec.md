# Feature Specification: Repositori Rapi dan Modular

**Feature Branch**: `012-repo-folder-reorg`

**Created**: 2026-12-18

**Status**: Draft

**Input**: User description: "Audit seluruh struktur folder dan file di repositori saat ini yang masih campur aduk. Rancang pemetaan pemindahan file ke struktur folder yang bersih dan modular, tanpa mengubah fungsionalitas utama program."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Pemetaan Struktur Folder yang Terdokumentasi (Priority: P1)

Maintainer membuka satu dokumen pemetaan. Dokumen itu memuat hasil audit struktur saat ini dan tujuan setiap berkas yang berpindah. Maintainer bisa menilai cakupan refaktor sebelum berkas disentuh.

**Why this priority**: Rancangan pemetaan adalah keluaran utama yang diminta. Tanpa peta, pemindahan berisiko dan sulit ditinjau.

**Independent Test**: Periksa dokumen pemetaan. Setiap berkas kandidat punya sumber dan tujuan. Setiap folder punya satu tanggung jawab.

**Acceptance Scenarios**:

1. **Given** struktur repo saat ini, **When** maintainer membaca dokumen audit, **Then** setiap folder yang mencampur tanggung jawab tercatat.
2. **Given** daftar berkas kandidat, **When** maintainer membaca peta pemindahan, **Then** setiap berkas punya path asal dan path tujuan yang eksplisit.
3. **Given** keputusan lokasi merek, **When** maintainer membaca peta, **Then** panduan merek dan logo resmi menuju `docs/brand/` atau `assets/brand/` sesuai konstitusi.

---

### User Story 2 - Berkas Berpindah Tanpa Mengubah Perilaku (Priority: P2)

Pengguna menjalankan program, CLI, dashboard, agen Android, dan agen iOS seperti sebelum refaktor. Perilaku utama tidak berubah.

**Why this priority**: Pemindahan tidak boleh merusak fungsi yang ada.

**Independent Test**: Jalankan seluruh gerbang uji dan build yang terdampak. Bandingkan hasil dengan kondisi sebelum refaktor.

**Acceptance Scenarios**:

1. **Given** berkas sudah berpindah, **When** tim menjalankan uji Rust, Android, dashboard, dan iOS, **Then** semua lulus.
2. **Given** berkas sudah berpindah, **When** pengembang memakai CLI dan skrip bantuan, **Then** perintah berjalan seperti sebelumnya.
3. **Given** berkas sudah berpindah, **When** pembaca membuka tautan di README dan spesifikasi, **Then** setiap path menunjuk lokasi baru.

---

### User Story 3 - Repositori Bersih dari Berkas Campuran (Priority: P3)

Maintainer meninjau isi repositori. Hanya kode sumber, tes, konfigurasi, dokumentasi final, dan aset final yang ada di repo.

**Why this priority**: Struktur bersih mencegah campuran muncul lagi.

**Independent Test**: Periksa daftar berkas tercommit. Tidak ada catatan pribadi, draf, berkas sementara, atau aset non-final.

**Acceptance Scenarios**:

1. **Given** repositori setelah pemindahan, **When** maintainer memeriksa berkas tercommit, **Then** dokumen dan aset merek berada di `docs/brand/` atau `assets/brand/`.
2. **Given** berkas lokal sementara, **When** maintainer memeriksa `.gitignore`, **Then** berkas itu diabaikan.
3. **Given** folder kosong atau berkas alat lokal, **When** maintainer memeriksa akar repo, **Then** tidak ada sisa campuran.

---

### Edge Cases

- Tautan relatif di README, spesifikasi lama, dan dokumen merek harus ikut diperbarui.
- Skrip bantuan yang memakai path relatif terhadap akar repo harus tetap menemukan berkasnya.
- Skrip build iOS yang memanggil proyek `Pagari` harus tetap berjalan dari lokasi barunya.
- Berkas yang diabaikan `.gitignore` tidak boleh ikut dipindahkan atau dihapus tanpa persetujuan.
- Riwayat git tetap utuh. Pemindahan memakai mekanisme rename yang terdeteksi git.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Audit MUST mencakup seluruh folder dan berkas tercommit di akar repo.
- **FR-002**: Setiap folder MUST punya satu tanggung jawab yang jelas.
- **FR-003**: Kode eksekusi, dokumentasi, konfigurasi, aset, dan skrip bantuan MUST tidak dicampur dalam satu folder.
- **FR-004**: Panduan merek dan logo resmi MUST berada di `docs/brand/` atau `assets/brand/`.
- **FR-005**: Catatan brainstorming, memory pribadi, dan berkas draf MUST tidak tersimpan di repo.
- **FR-006**: Setiap berkas yang berpindah MUST punya path asal dan path tujuan yang tercatat.
- **FR-007**: Setiap path impor dan referensi MUST diperbarui setelah pemindahan.
- **FR-008**: Setiap gerbang uji dan build terdampak MUST lulus setelah pemindahan.
- **FR-009**: Fungsionalitas utama program MUST tidak berubah.
- **FR-010**: Batas crate dan arsitektur dasar MUST tidak berubah tanpa persetujuan maintainer.

### Audit Snapshot

Kondisi saat ini yang teridentifikasi:

- `docs/branding/pagari-saja/` mencampur panduan merek, logo SVG/PNG, ikon web, potongan HTML, dan manifest web.
- `scripts/` mencampur skrip diagnostik perangkat (`measure-battery.sh`, `measure-failover.sh`) dengan alat audit SVG (`svg_audit.py`, `svglib.py`).
- `ios-agent/` mencampur proyek Swift `Pagari/` dengan skrip build di akar folder.
- `docs/specs/` berisi draf lokal yang diabaikan git. `specs/` berisi spesifikasi fitur resmi.
- Folder `opg/` hanya berisi `.DS_Store` tanpa berkas tercommit.
- Berkas `.DS_Store`, `local.properties`, `node_modules/`, `dist/`, dan `target/` masih ada di working tree lokal.
- Folder sumber (`opg-core`, `opg-net`, `opg-cli`, `android-agent`, `desktop-dashboard`, `remote`) sudah punya batas tanggung jawab.

### Move Mapping

| Sumber | Tujuan | Alasan |
|--------|--------|--------|
| `docs/branding/pagari-saja/panduan-merek.md` | `docs/brand/pagari-saja/panduan-merek.md` | Panduan merek adalah dokumentasi |
| `docs/branding/pagari-saja/lockups/kontras-wcag.md` | `docs/brand/pagari-saja/kontras-wcag.md` | Catatan aksesibilitas adalah dokumentasi |
| `docs/branding/pagari-saja/*.svg` | `assets/brand/pagari-saja/` | Logo resmi adalah aset final |
| `docs/branding/pagari-saja/color/*` | `assets/brand/pagari-saja/color/` | Ikon merek adalah aset final |
| `docs/branding/pagari-saja/lockups/*` | `assets/brand/pagari-saja/lockups/` | Lockup adalah aset final |
| `docs/branding/pagari-saja/web/*` | `assets/brand/pagari-saja/web/` | Ikon dan potongan web adalah aset final |
| `scripts/measure-battery.sh` | `scripts/diagnostics/measure-battery.sh` | Skrip diagnostik |
| `scripts/measure-failover.sh` | `scripts/diagnostics/measure-failover.sh` | Skrip diagnostik |
| `scripts/svg_audit.py` | `scripts/brand/svg_audit.py` | Alat audit aset merek |
| `scripts/svglib.py` | `scripts/brand/svglib.py` | Pustaka alat audit merek |
| `ios-agent/build-core.sh` | `ios-agent/scripts/build-core.sh` | Skrip bantuan dipisah dari proyek |
| `ios-agent/select-core.sh` | `ios-agent/scripts/select-core.sh` | Skrip bantuan dipisah dari proyek |

Referensi yang wajib diperbarui: `README.md`, `.gitignore`, `specs/001-branding-pagari-saja/`, `ios-agent/README.md`, dan komentar penggunaan di skrip.

### Key Entities

- **Peta Pemindahan**: Daftar pasangan path asal dan path tujuan untuk setiap berkas.
- **Folder Tanggung Jawab**: Folder dengan satu peran, misalnya dokumentasi, aset, skrip, atau kode.
- **Daftar Referensi**: Kumpulan path di dokumen, konfigurasi, dan kode yang menunjuk berkas dipindah.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Dokumen pemetaan mencakup 100% berkas kandidat yang diaudit dengan path asal dan tujuan.
- **SC-002**: 0 berkas dokumentasi merek tersisa di folder aset, dan 0 aset merek tersisa di folder dokumentasi.
- **SC-003**: 100% gerbang uji dan build terdampak lulus setelah pemindahan.
- **SC-004**: 0 referensi rusak yang menunjuk path lama di berkas tercommit.
- **SC-005**: 0 catatan pribadi, draf, atau berkas sementara baru yang tercommit.

## Assumptions

- Panduan dan catatan merek masuk `docs/brand/`. Logo dan aset web final masuk `assets/brand/`.
- Batas crate dan folder sumber yang sudah modular tidak berubah.
- Berkas yang diabaikan `.gitignore` adalah berkas lokal dan tidak menjadi bagian refaktor tercommit.
- Pemindahan dilakukan dalam satu perubahan terpisah dari perubahan perilaku.
