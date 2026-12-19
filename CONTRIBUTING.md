# Berkontribusi ke Pagari Saja

Terima kasih sudah mau membantu. Dokumen ini menjelaskan cara berkontribusi tanpa merusak build utama.

Semua interaksi tunduk pada [Code of Conduct](CODE_OF_CONDUCT.md).

## Sebelum mulai

- **Bug atau celah keamanan?** Celah keamanan **tidak** lewat issue publik — ikuti [SECURITY.md](SECURITY.md).
- **Fitur baru/perubahan besar?** Buka issue dulu untuk didiskusikan sebelum menulis kode, supaya arah dan arsitektur sejalan.
- **Perbaikan kecil (typo, dokumentasi, bug jelas)?** Langsung buka Pull Request.

Cari titik masuk di issue berlabel [`good-first-issue`](https://github.com/rezzapratama/Pagari-Saja/issues?q=is%3Aissue+is%3Aopen+label%3Agood-first-issue) dan [`help-wanted`](https://github.com/rezzapratama/Pagari-Saja/issues?q=is%3Aissue+is%3Aopen+label%3Ahelp-wanted).

## Peta repo

- `code/` berisi sumber semua platform.
- `docs/` berisi keputusan dan catatan. Mulai dari `docs/decisions.md`.
- `specs/` berisi catatan spec. Spec lama memakai path lama. Lihat `specs/PATH-HISTORY.md`.
- `assets/` berisi aset merek.
- `.specify/memory/constitution.md` adalah aturan proyek yang dibagi lewat repo.
- `local/`, `AGENTS.md`, `.claude/`, dan `.opencode/` hanya lokal. Berkas itu tidak ada di klon baru.

## Prinsip yang tidak bisa ditawar

Pagari Saja punya batasan arsitektur yang ketat. PR yang melanggarnya akan ditolak:

- **Tanpa server developer, VPS, atau cloud berbayar.** Semua koneksi serverless (LAN/P2P).
- **Local-first.** Data pengguna tidak dikirim ke pihak ketiga; tidak ada telemetri diam-diam.
- **Tanpa kunci rahasia tertanam** (FCM, APNs, service account, auth key) di dalam aplikasi atau repo.
- **End-to-end encryption** untuk komunikasi antarperangkat; kunci tidak keluar dari perangkat.
- **UI utama bahasa Indonesia** lewat sistem i18n (string di file terjemahan, bukan di-hardcode).

## Alur kerja Git

1. **Fork** repo (atau buat branch bila kamu anggota tim inti).
2. Buat branch dari `main`: `feat/<ringkas>`, `fix/<ringkas>`, atau `docs/<ringkas>`.
3. Buat perubahan kecil dan fokus. Satu PR = satu tujuan.
4. Pastikan CI lulus secara lokal (lihat di bawah).
5. Buka **Pull Request** ke `main`. Isi template PR; tautkan issue terkait (`Closes #123`).
6. PR butuh minimal satu review yang menyetujui + CI hijau sebelum merge.

`main` selalu dalam kondisi bisa dirilis. Semua perubahan masuk lewat PR, tidak pernah push langsung. Detail aturan branch protection ada di [docs/branch-protection.md](docs/branch-protection.md).

## Standar kode

### Rust (inti: `opg-core`, `opg-net`)

Sebelum push, jalankan dan pastikan bersih:

```bash
cargo fmt   --manifest-path code/opg-core/Cargo.toml --all -- --check
cargo clippy --manifest-path code/opg-core/Cargo.toml --all-targets -- -D warnings
cargo test  --manifest-path code/opg-core/Cargo.toml
```

(Ulangi untuk `opg-net`.) CI menjalankan hal yang sama di setiap PR.

- Inti Rust **murni** (tanpa I/O) dan ditulis dengan **TDD**: tulis test lebih dulu. I/O (TCP, mDNS) tinggal di crate terpisah.
- Logika keamanan/kripto baru wajib disertai test, termasuk kasus gagal (input salah, replay, dll.).

### Komit & review

- Pesan commit: baris pertama ringkas (imperatif), badan menjelaskan *kenapa* bila perlu.
- Setiap PR ditinjau dari tiga sisi: **logika**, **keamanan/izin OS**, dan **keterbacaan**.
- Fitur yang menyentuh izin sistem (autostart, background service, pembatasan akses) diuji langsung di perangkat/emulator sebelum merge.

## Dukungan OS

Melaporkan hasil uji di versi OS tertentu sangat membantu. Gunakan template issue **"Dukungan OS"** dan sertakan OS, versi, perangkat, serta langkah uji.

## Lisensi kontribusi

Dengan berkontribusi, kamu setuju karyamu dilisensikan di bawah [MPL-2.0](LICENSE), lisensi proyek ini.
