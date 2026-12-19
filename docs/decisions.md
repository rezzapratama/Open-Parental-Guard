# Decisions

Load-bearing decisions only. Each: date, WHY, impact. **Check before "fixing"
something that looks wrong — it may be intentional.**

Berkas ini dipromosikan dari `memory/decisions.md` pada 2026-12-18. Catatan
kerja sesi tetap lokal di `memory/`.

---

## 2026-12-19 — Konvensi domain model
**Why:** Skill `domain-modeling` terpasang tetapi belum punya aturan tata letak. Artefak bawaan skill (`GLOSSARY.md` di akar, `docs/adr/`) akan menambah sumber istilah dan keputusan kedua.
**Impact:** Glosarium tinggal di `docs/GLOSSARY.md`. Keputusan tetap di `docs/decisions.md`, bukan `docs/adr/`. Skill dipakai saat istilah berubah, glosarium disunting, atau keputusan dicatat. Tanpa amendemen konstitusi.
**Status:** active

## 2026-12-19 — Spec historis diberi anotasi path
**Why:** 42 berkas spec memuat path lama setelah kode pindah ke `code/` dan konteks ke `local/`. Menulis ulang isi akan mengaburkan catatan keputusan.
**Impact:** Setiap berkas berpath lama mendapat satu catatan ke `specs/PATH-HISTORY.md`. Referensi merek dipetakan ke `assets/brand/` atau `docs/brand/`. Peta 012 boleh berubah hanya pada referensi merek. Spec 013 mencatat aturannya. Keputusan "ganti semua" diterima: kolom asal dan tujuan di peta 012 boleh menjadi sama, dan struktur tabel dipertahankan.
**Status:** active

## 2026-12-19 — Sumber kode dipindah ke `code/`
**Why:** Modul sumber bercampur dengan dokumentasi, aset, dan state agen di akar repo. Satu wadah memberi batas yang jelas.
**Impact:** Delapan folder dipindah dengan `git mv`. Path relatif antar crate tetap valid. `.gitignore`, CI, README, CONTRIBUTING, dan AGENTS.md diperbarui. Uji Rust dan desktop lulus. Uji Android menunggu runner ber-Java.
**Status:** active

## 2026-12-19 — Konteks agen dipindah ke `local/`
**Why:** Memory, handoff, research, dan draf adalah berkas lokal. Akar repo harus hanya berisi kode, catatan, dan konfigurasi kontributor.
**Impact:** `memory/`, `handoff/`, `research/`, dan `docs/specs/` pindah ke `local/`. `/local/` masuk `.gitignore`. Folder tool tetap di root. Branding duplikat dihapus setelah verifikasi hash. `final/` pindah ke `assets/brand/pagari-saja/final/`.
**Status:** active

## 2026-12-19 — Peta peran dokumentasi
**Why:** Audit docs-governance gagal karena tautan rusak dan peran dokumen belum terpetakan.
**Impact:** `.governance/docs-map.json` memetakan constitution, agents, map, context, dan history ke berkas yang sudah ada. Dua tautan issue rusak diperbaiki. Tidak ada berkas peran kosong yang dibuat.
**Status:** active

## 2026-12-19 — Konstitusi v1.5.1: konstitusi adalah berkas bersama
**Why:** Baris 191 dan 202 menyatakan `.specify/` dan konstitusi tidak masuk PR. Kenyataannya `.specify/memory/constitution.md` tracked di git sejak keputusan 2026-12-18. Kontradiksi ini membingungkan kontributor baru.
**Impact:** Alur Kerja Pengembangan dan Governance diklarifikasi. Konstitusi dibagi lewat repo. Sisa `.specify/` tetap lokal. Amendemen konstitusi masuk PR tersendiri. Versi naik PATCH 1.5.0 → 1.5.1.
**Status:** active

## 2026-12-19 — Nomor di daftar izin menang atas daftar blokir
**Why:** Quickstart spec 011 mendefinisikan daftar izin sebagai pengecualian eksplisit orang tua. Nomor darurat tetap diperiksa lebih dulu. Perilaku lama (blokir menang) membuat pengecualian tidak berguna.
**Impact:** `opg-core/src/policy/matcher.rs` memeriksa daftar izin sebelum daftar blokir. Uji `allow_wins_over_block` dan `allowed_numbers_win_in_any_format` mengunci urutan ini. Diverifikasi live di emulator: nomor `5551234` di kedua daftar berdering (`reason=ALLOWED`). Tool `allow` tetap tidak menembus paket yang diblokir.
**Status:** active

## 2026-12-18 — Spec 012: `opg-cli` tetap di luar repositori
**Why:** Folder sumber `opg-cli/` diabaikan `.gitignore` sejak commit `cf24f05` dan tidak pernah terlacak. README memuat tiga perintah `cargo run --manifest-path opg-cli/Cargo.toml` yang gagal di klon baru. Maintainer memilih tidak menerbitkan sumber CLI.
**Impact:** Bagian "CLI" dan baris status CLI dihapus dari `README.md`. Aturan `opg-cli/` di `.gitignore` dipertahankan sebagai keputusan yang disengaja. Konstitusi XII tetap menyebut `opg-cli` sebagai lokasi CLI diagnostik; crate itu hanya ada di lokal maintainer. Melacak sumber CLI memerlukan keputusan baru.
**Status:** superseded (2026-12-18 oleh entri "`opg-cli` dilacak")

## 2026-12-18 — Spec 012: proses cabang dikoreksi
**Why:** Commit `32be033` (perapian folder spec 012) masuk langsung ke `main` dan `origin/main` tanpa pull request. Konstitusi XI menuntut perubahan arsitektur lewat spec, dan konstitusi melarang push langsung ke `main`.
**Impact:** Sisa pekerjaan spec 012 dikerjakan di cabang `012-repo-folder-reorg` dan digabungkan lewat pull request. Riwayat `32be033` tidak ditulis ulang. Tidak ada perubahan kode pada commit itu.
**Status:** active

## 2026-12-18 — Spec 012: `opg-cli` dilacak
**Why:** Maintainer mengubah keputusan. `README.md` dan konstitusi XII menyebut crate CLI. Klon baru harus bisa menjalankan `info`, `pair-code`, dan `keygen`. Crate lulus `cargo fmt --check` dan `cargo clippy -D warnings`. Sumbernya bebas blok private key dan path lokal absolut.
**Impact:** Aturan `opg-cli/` dihapus dari `.gitignore`. `opg-cli/Cargo.toml`, `opg-cli/Cargo.lock`, dan `opg-cli/src/main.rs` terlacak. `opg-cli` masuk deteksi crate di `.github/workflows/core-ci.yml`. Bagian "CLI" dan baris status CLI kembali ke `README.md`. Build `target/` tetap diabaikan `**/target/`.
**Status:** active

## 2026-12-18 — Perapian folder repo sesuai spec 012
**Why:** `docs/branding/pagari-saja/` mencampur panduan merek dan aset final. Skrip diagnostik, alat audit SVG, dan skrip bantuan iOS tersebar di root folder masing-masing.
**Impact:** Panduan merek pindah ke `docs/brand/pagari-saja/`. Aset final pindah ke `assets/brand/pagari-saja/`. Skrip diagnosa pindah ke `scripts/diagnostics/`. Alat audit SVG pindah ke `scripts/brand/`. Skrip bantuan iOS pindah ke `ios-agent/scripts/`. Semua referensi dan path internal diperbarui.
**Status:** active

## 2026-12-18 — Konstitusi v1.3.1: uji wajib, kode modular, galat konsisten, kompatibilitas, arsitektur beku
**Why:** Tata kelola proyek harus mengikat perubahan kode, bukan hanya menjadi praktik. Prinsip VI diperluas dan prinsip VIII sampai XI ditambahkan. PATCH 1.3.1 menyelaraskan gerbang clippy dengan `core-ci.yml` dan melengkapi daftar modul `opg-core`.
**Impact:** Perubahan arsitektur dasar wajib punya spec dan persetujuan maintainer sebelum kode. Perubahan kontrak bersifat aditif. Perubahan yang memutus wajib menaikkan versi protokol dan wajib punya migrasi serta rollback. Konstitusi tersimpan di `.specify/memory/constitution.md` dan di-track git; sisa folder `.specify/` tetap lokal.
**Status:** active

## 2026-12-18 — Batas repo: konstitusi masuk, dokumen kerja lokal
**Why:** `docs/specs/` dan `handoff/` tadinya tracked sekaligus diabaikan, jadi status campur. `.specify/` diabaikan utuh, padahal konstitusi dirujuk `specs/001-branding-pagari-saja/plan.md`.
**Impact:** 10 file `docs/specs/` dan `handoff/` di-untrack (salinan disk tetap). `branding/` di-anchor jadi `/branding/` dan `memory/` jadi `/memory/`. Hanya `.specify/memory/constitution.md` yang tracked. Catatan handoff dan draf rencana berikutnya tetap lokal.
**Status:** active

## 2026-12-17 — Worktree di luar repo, commit/push boleh saat diminta
**Why:** worktree di dalam working tree membuat status git kotor dan berisiko ditambahkan sebagai repo embedded. Larangan commit di handoff menghambat tugas.
**Impact:** worktree tinggal di luar repo (`~/opg-worktrees`). `AGENTS.md` mengizinkan commit/push setelah verifikasi. Berkas agen lokal tetap tidak masuk PR.
**Status:** active

## 2026-12-11 — Adopted Anchor memory discipline
**Why:** keep agent memory verifiable and prevent re-litigating settled choices.
**Impact:** memory ledger + @meta anchors + integrity hooks are now in effect.
**Status:** active
