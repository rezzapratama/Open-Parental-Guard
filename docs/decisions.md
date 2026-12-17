# Decisions

Load-bearing decisions only. Each: date, WHY, impact. **Check before "fixing"
something that looks wrong — it may be intentional.**

Berkas ini dipromosikan dari `memory/decisions.md` pada 2026-12-18. Catatan
kerja sesi tetap lokal di `memory/`.

---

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
