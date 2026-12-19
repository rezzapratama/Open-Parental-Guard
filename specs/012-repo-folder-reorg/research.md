> Catatan historis: path non-merek adalah keadaan sebelum pemindahan. Referensi merek sudah dipetakan ke lokasi baru. Peta lama → baru: specs/PATH-HISTORY.md.

# Research: Repositori Rapi dan Modular (012)

**Status**: selesai. Seluruh keputusan final.
**Tanggal**: 2026-12-18
**Commit acuan**: `32be033` (sama dengan `origin/main`)

## Temuan audit

- Commit `32be033` memindahkan 44 berkas. 38 berkas identik. 6 berkas berubah hanya pada komentar pemakaian.
- Commit yang sama memperbarui 12 berkas referensi dan menambah 2 berkas spec.
- Commit tidak menyentuh berkas `.rs` atau `Cargo.*`. Batas crate Rust Inti tidak berubah.
- Gerbang Rust di `32be033` lulus. `opg-core`: 208 uji lulus, 0 gagal, 4 diabaikan. `opg-net`: 12 uji lulus, 0 gagal, 1 diabaikan. `cargo fmt --check` dan `cargo clippy -D warnings` bersih untuk kedua crate.
- Pemeriksaan path di seluruh berkas `*.md` tercommit menemukan 0 referensi lama yang masih dipakai. Dua penyebutan path lama bersifat historis: kolom sumber di `spec.md` dan alasan perubahan di `docs/decisions.md`.
- Lima skrip shell lulus `bash -n`. Dua berkas Python lulus pemeriksaan sintaks. `scripts/brand/svg_audit.py --help` berjalan dari lokasi baru.
- 0 berkas `.DS_Store`, `local.properties`, `node_modules/`, `dist/`, atau `target/` yang tercommit.
- Satu celah audit: folder sumber `opg-cli/` tidak memiliki berkas tercommit. Aturan `.gitignore:57` mengabaikannya.

## Keputusan

### D-1: `opg-cli` dilacak (diputuskan maintainer, 2026-12-18)

- **Decision**: Lacak `opg-cli/Cargo.toml`, `opg-cli/Cargo.lock`, dan `opg-cli/src/main.rs`. Hapus aturan `opg-cli/` di `.gitignore`. Tambahkan `opg-cli` ke deteksi crate di `.github/workflows/core-ci.yml`. Kembalikan blok CLI di `README.md`.
- **Rationale**: `README.md` mendokumentasikan tiga perintah `cargo run --manifest-path opg-cli/Cargo.toml`. Klon baru tidak memiliki `opg-cli/`, jadi ketiga perintah gagal. Konstitusi XII menyebut `opg-cli` sebagai lokasi CLI diagnostik. Crate lulus `cargo fmt --check`, `cargo clippy -D warnings`, dan `cargo test`. Sumber bebas blok private key dan path lokal absolut. Keputusan tercatat di `docs/decisions.md`.
- **Alternatives considered**: Hapus tiga perintah dari `README.md` dan biarkan `opg-cli/` diabaikan. Sempat dipilih, lalu dibatalkan: konstitusi XII tetap menyebut crate itu, jadi klon baru tetap tidak dapat menjalankan CLI.
- **Risiko**: Crate CLI masuk sumber publik di bawah MPL-2.0. Crate tidak punya uji sendiri; ia membungkus `opg-core` dan `opg-net`.

### D-2: `scripts/brand/svglib.py` tidak diubah

- **Decision**: Tidak mengubah `svglib.py`.
- **Rationale**: `scripts/brand/svglib.py:24` menghitung `SKILL_DIR` dua tingkat di atas berkas. Sebelum pemindahan hasilnya adalah akar repo. Sesudah pemindahan hasilnya adalah `scripts/`. Variabel `LIBRARY_DIR` adalah `<SKILL_DIR>/assets/library`. Folder `assets/` belum ada di akar repo sebelum `32be033`, jadi pustaka referensi tidak pernah ada di repo. Audit membaca statistik pustaka secara opsional, jadi keluaran audit tidak berubah.
- **Alternatives considered**: Tambah satu `os.path.dirname` untuk mengembalikan path relatif akar repo. Ditolak: path itu akan menempatkan pustaka referensi pihak ketiga di bawah `assets/`, yang konstitusi XIII sediakan untuk aset final.

### D-3: Pekerjaan tersisa lewat cabang dan pull request

- **Decision**: Kerjakan sisa pekerjaan di cabang `012-repo-folder-reorg`. Gabungkan lewat pull request ke `main`. Jangan tulis ulang riwayat git.
- **Rationale**: Commit `32be033` masuk langsung ke `main` dan `origin/main`. Nilai `BRANCH` dari `setup-plan.sh` adalah `012-repo-folder-reorg`. Konstitusi melarang push langsung ke `main`. Penulisan ulang riwayat pada remote bersama berisiko tinggi dan tidak memberi manfaat.
- **Alternatives considered**: Force-push `main` hasil penulisan ulang. Ditolak: tidak dapat dibatalkan dan berdampak ke semua pengguna clone.

### D-4: Berkas spec di `specs/` bukan "berkas draf" FR-005

- **Decision**: Berkas di `specs/<nomor>-<fitur>/` adalah dokumen siklus fitur yang diatur konstitusi. FR-005 berlaku untuk draf lepas di luar `specs/`.
- **Rationale**: Konstitusi XI mewajibkan perubahan arsitektur lewat spec di `specs/`. `specs/010-filter-import/spec.md` dan `specs/012-repo-folder-reorg/spec.md` berstatus Draft dan tercommit. Draf lepas (`docs/specs/`, `docs/arsitektur.*`) diabaikan `.gitignore` dan tetap lokal.

### D-5: Nomor 012 dipakai dua fitur

- **Decision**: Selalu gunakan nama cabang lengkap `012-repo-folder-reorg`. Penomoran ulang di luar lingkup.
- **Rationale**: Cabang `012-remote-onboarding` ada di lokal dan di `origin`. Cabang itu berisi satu commit fitur lain. Nama cabang lengkap mencegah tertukar.

### D-6: Tumpukan teknologi tidak berubah

- **Decision**: Tidak menambah bahasa, dependensi, Cargo workspace, atau alat baru.
- **Rationale**: Rust Inti tetap di `opg-core` dan `opg-net` dengan manifest masing-masing. Skrip bantuan tetap memakai bash dan pustaka standar Python.

### D-7: Verifikasi manual tanpa penjaga CI baru

- **Decision**: Verifikasi memakai perintah di `quickstart.md`. Tidak ada job CI baru.
- **Rationale**: Spec 012 memakai pemeriksaan maintainer sebagai kriteria penerimaan. Konstitusi XIII mewajibkan pemeriksaan di setiap pull request.
- **Alternatives considered**: Tambah job CI pemeriksa tata letak. Ditolak: tidak diminta spec dan menambah biaya pemeliharaan.
