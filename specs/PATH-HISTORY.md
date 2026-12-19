# Path History

Peta path sebelum dan sesudah pemindahan struktur repo 2026-12-19.
Dokumen di `specs/001-013` adalah catatan historis.
Path lama tidak ditulis ulang. Berkas yang memuatnya diberi catatan di baris pertama.

| Prefix lama | Tujuan baru | Status | Keterangan |
|---|---|---|---|
| `opg-core/` | `code/opg-core/` | dipindah | Modul Rust inti |
| `opg-net/` | `code/opg-net/` | dipindah | Transport Rust |
| `opg-cli/` | `code/opg-cli/` | dipindah | CLI Rust |
| `android-agent/` | `code/android-agent/` | dipindah | Aplikasi Android |
| `ios-agent/` | `code/ios-agent/` | dipindah | Aplikasi iOS |
| `desktop-dashboard/` | `code/desktop-dashboard/` | dipindah | Dashboard desktop |
| `remote/` | `code/remote/` | dipindah | Shim remote |
| `scripts/` | `code/scripts/` | dipindah | Skrip bantuan |
| `memory/` | `local/ai/memory/` | dipindah | Ingatan agen. Lokal. |
| `handoff/` | `local/ai/handoff/` | dipindah | Serah terima. Lokal. |
| `research/` | `local/notes/research/` | dipindah | Riset. Lokal. |
| `branding/` | `assets/brand/` atau `docs/brand/` | dipindah | Aset merek. Lihat aturan penggantian. |

## Aturan Penggantian Merek

1. `docs/branding/<rest>` → `docs/brand/<rest>` bila target ada.
2. `branding/<rest>` → `assets/brand/<rest>` bila target ada.
3. Bila tidak ada → tandai `[dihapus: branding/<rest>]`.

Folder `assets/brand/pagari-saja/final/` dihapus pada 2026-12-19 karena duplikat.
Dokumen merek ada di `docs/brand/`. Aset ada di `assets/brand/pagari-saja/`.

## Catatan Historis

Berkas reguler:

```markdown
> Catatan historis: path di dokumen ini adalah keadaan sebelum pemindahan. Peta lama → baru: specs/PATH-HISTORY.md.
```

Berkas di `specs/012-repo-folder-reorg`:

```markdown
> Catatan historis: path non-merek adalah keadaan sebelum pemindahan. Referensi merek sudah dipetakan ke lokasi baru. Peta lama → baru: specs/PATH-HISTORY.md.
```
