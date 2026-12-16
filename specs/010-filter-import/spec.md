# Feature Specification: Impor Filter List

**Feature Branch**: `010-filter-import`

**Created**: 2026-12-16

**Status**: Draft

**Input**: User description: "Impor daftar filter domain dari berkas dan terapkan blokir. Jangan terapkan pengecualian di v1 agar tujuan parental tidak melemah. Laporkan aturan yang dilewati."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Impor dan blokir domain dari berkas (Priority: P1)

Orang tua mengimpor berkas filter domain. Pagari menampilkan ringkasan. Setelah diaktifkan, domain pada daftar diblokir di ponsel anak.

**Why this priority**: Ini fungsi inti. Tanpa impor dan penerapan, tidak ada fitur.

**Independent Test**: Impor berkas kecil berisi `||example.com^`, aktifkan, lalu buka `example.com` di emulator. Pastikan gagal. Buka `example.org`. Pastikan berhasil.

**Acceptance Scenarios**:

1. **Given** berkas valid berisi 100 aturan domain, **When** diimpor, **Then** laporan menyebut 100 diterima dan 0 dilewati.
2. **Given** langganan aktif, **When** aturan disegarkan, **Then** `example.com` masuk `blocked_domains`.
3. **Given** langganan dinonaktifkan, **When** aturan disegarkan, **Then** domain dari langganan itu hilang dan domain manual tetap ada.

---

### User Story 2 - Aturan tak didukung dilaporkan tanpa melemahkan blokir (Priority: P2)

Orang tua mengimpor berkas campuran. Sebagian aturan memakai regex, opsi, atau pengecualian `@@`. Pagari hanya menerapkan aturan blokir domain yang didukung. Pengecualian tidak pernah membuka domain. Laporan menunjukkan jumlah per alasan.

**Why this priority**: Impor diam-diam yang membuang aturan menyesatkan. Pengecualian dari daftar pihak ketiga tidak boleh melemahkan tujuan parental.

**Independent Test**: Impor berkas berisi `||example.com^`, `@@||api.example.com^`, dan `||ads.com^$third-party`. Pastikan `api.example.com` tetap diblokir bila `example.com` diblokir. Laporan menyebut satu aturan `exception` dan satu `options`.

**Acceptance Scenarios**:

1. **Given** baris `@@||api.example.com^`, **When** diimpor, **Then** baris dilaporkan sebagai `exception` dan tidak ada domain yang dibuka.
2. **Given** `example.com` diblokir dari langganan, **When** `@@||api.example.com^` ada di berkas yang sama, **Then** `api.example.com` tetap diblokir.
3. **Given** berkas berisi 5 cosmetic rule, **When** diimpor, **Then** laporan menyebut 5 dilewati dengan alasan `cosmetic`.
4. **Given** aturan wildcard `||*.example.com^`, **When** diimpor, **Then** aturan dilewati dengan alasan `wildcard`.
5. **Given** laporan impor, **When** dijumlahkan, **Then** total diterima plus total dilewati sama dengan total baris aturan.

---

### User Story 3 - Kelola langganan dan pratinjau (Priority: P3)

Orang tua melihat daftar langganan, ukuran, tanggal impor, dan jumlah aturan. Ia dapat menonaktifkan, menghapus, atau mengimpor ulang.

**Why this priority**: Tanpa pengelolaan, impor salah tidak bisa dibatalkan.

**Independent Test**: Impor dua berkas, nonaktifkan satu, hapus yang lain, lalu pastikan payload hanya memuat domain dari yang aktif.

**Acceptance Scenarios**:

1. **Given** dua langganan aktif, **When** satu dinonaktifkan, **Then** payload tidak lagi memuat domainnya.
2. **Given** langganan dihapus, **When** dashboard dibuka lagi, **Then** langganan tidak muncul dan berkasnya hilang.
3. **Given** pratinjau impor, **When** pengguna membatalkan, **Then** tidak ada langganan tersimpan.

---

### Edge Cases

- Berkas kosong atau hanya komentar. Import ditolak dengan pesan jelas.
- Baris CRLF, spasi di awal, dan komentar inline hosts. Diperlakukan benar.
- BOM UTF-8. Dibuang.
- Baris lebih dari 4.096 karakter. Dilewati dan dilaporkan.
- Domain duplikat. Disimpan sekali, tetapi setiap baris valid tetap dihitung `accepted_block`.
- Baris `@@` tanpa blokir pasangan. Tetap dilaporkan `exception`, tidak berefek.
- Domain dengan karakter non-ASCII. Dilewati, alasan `invalid_domain`. IDN harus punycode.
- IP literal. Dilewati, alasan `ip_rule`.
- Aturan `||domain/path^`. Dilewati, alasan `path`.
- Jumlah domain melebihi batas. Seluruh import ditolak. Tidak ada pemotongan diam-diam.
- Berkas yang sama diimpor dua kali. Dashboard mendeteksi `hash` sama dan menawarkan ganti atau batal.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Sistem MUST menerima berkas UTF-8 lokal dari pemilih berkas dashboard. Maks 8 MiB.
- **FR-002**: Sistem MUST menerima sintaks: komentar `!` dan `#`, `||domain^`, `0.0.0.0 domain`, `127.0.0.1 domain`, `:: domain`, dan domain polos.
- **FR-003**: Sistem MUST menolak aturan lain dan menghitungnya per alasan: `exception`, `cosmetic`, `regex`, `wildcard`, `options`, `path`, `ip_rule`, `invalid_domain`, `too_long`, `other`.
- **FR-004**: Sistem MUST menormalisasi domain dengan `normalize_domain` sebelum disimpan.
- **FR-005**: Sistem MUST menyimpan langganan dengan `id`, `name`, `source_label`, `imported_at_ms`, `hash`, `enabled`, `blocked`, dan `report`.
- **FR-006**: Sistem MUST menghitung domain efektif sebagai gabungan domain dari semua langganan aktif, `blocked_domains` manual, dan hasil perluasan katalog aplikasi.
- **FR-007**: Sistem MUST NOT menerapkan baris `@@` di v1. Setiap baris `@@` MUST dilaporkan sebagai `exception` dan MUST NOT membuka domain apa pun.
- **FR-008**: Sistem MUST menggabungkan hasil ke `blocked_domains` di payload `/rules`. Wire agen tidak berubah.
- **FR-009**: Dashboard MUST menampilkan ringkasan sebelum aktivasi: jumlah diterima, dilewati per alasan, dan contoh domain.
- **FR-010**: Dashboard MUST menyediakan aktifkan, nonaktifkan, hapus, dan impor ulang per langganan.
- **FR-011**: Batas: 8 langganan, 250.000 domain blokir per langganan, 300.000 domain efektif total, 4.096 karakter per baris.
- **FR-012**: Import yang melewati batas MUST ditolak penuh. Langganan lama tidak berubah.
- **FR-013**: Sistem MUST menolak impor duplikat `hash` kecuali pengguna memilih ganti.
- **FR-014**: Sistem MUST tidak mengunduh berkas dari jaringan dan MUST tidak membundel daftar pihak ketiga.
- **FR-015**: `PolicyEngine` MUST memakai `DomainMatcher` terkompilasi. Pemeriksaan MUST O(jumlah label host).
- **FR-016**: Sistem MUST menampilkan ukuran serialisasi payload `/rules` di dashboard bila melebihi 1 MiB.
- **FR-017**: Tidak ada berkas impor yang boleh membuka akses di v1. Perubahan yang membuka akses hanya boleh dari tindakan eksplisit orang tua.

### Key Entities

- **FilterSubscription**: Satu berkas terimpor. Atribut: metadata, himpunan domain blokir, laporan.
- **ImportReport**: Hitungan per kategori aturan dan daftar contoh baris yang dilewati.
- **EffectiveDomainSet**: Gabungan domain semua langganan aktif, blokir manual, dan katalog aplikasi.

## Success Criteria *(measurable, technology-agnostic)*

- **SC-001**: Berkas uji berisi 206.000 aturan bentuk AdGuard DNS dapat diimpor dalam batas yang ditetapkan, dengan laporan akurat.
- **SC-002**: 100 persen baris `@@` dilaporkan sebagai `exception` dan tidak membuka satu domain pun.
- **SC-003**: Nonaktifkan langganan mengembalikan payload ke kondisi sebelumnya.
- **SC-004**: Pemeriksaan satu domain pada 200.000 aturan selesai di bawah 1 ms di mesin pengembang.
- **SC-005**: Berkas rusak atau melewati batas tidak mengubah langganan lama.
- **SC-006**: 100 persen aturan tak didukung dilaporkan, tidak ada yang dibuang diam-diam.

## Assumptions

- Pengguna menyediakan berkas. Pagari tidak menjadi penyalur daftar pihak ketiga.
- Legal: impor pengguna bukan distribusi. Tinjauan lisensi diperlukan sebelum unduhan otomatis.
- Angka batas adalah penjaga awal, bukan hasil benchmark. Ukur sebelum menaikkan.
- Pengecualian adalah spec berikutnya. Spec itu wajib membuktikan presedensi yang tidak melemahkan blokir manual atau parental.
- DoH, QUIC, dan IP literal tetap menjadi batas filter DNS seperti dicatat di 005.
