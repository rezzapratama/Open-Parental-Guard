# Kontrak: Impor Filter List

## Format Berkas

- Encoding UTF-8. BOM dibuang.
- Satu aturan per baris.
- Komentar: baris diawali `!` atau `#`.
- Komentar inline hosts: `#` setelah domain.
- Spasi awal dan akhir diabaikan.

## Sintaks Diterima

| Bentuk | Arti |
|---|---|
| `\|\|example.com^` | Blokir `example.com` dan subdomain |
| `0.0.0.0 example.com` | Blokir |
| `127.0.0.1 example.com` | Blokir |
| `:: example.com` | Blokir |
| `example.com` | Blokir |

## Sintaks Ditolak

| Alasan | Contoh |
|---|---|
| `exception` | `@@\|\|example.com^` |
| `cosmetic` | `example.com##.ad` |
| `regex` | `/^ads\./` |
| `wildcard` | `\|\|*.example.com^` |
| `options` | `\|\|ads.com^$third-party` |
| `path` | `\|\|example.com/ads^` |
| `ip_rule` | `\|\|192.0.2.1^` |
| `invalid_domain` | `\|\|exa mple.com^` |
| `too_long` | Baris > 4.096 karakter |
| `other` | Bentuk lain |

Baris `exception` tidak pernah diterapkan sebagai allowlist di v1.

## Laporan Impor

```json
{
  "total_lines": 206623,
  "accepted_block": 205736,
  "skipped": {"exception": 216, "wildcard": 12, "regex": 8, "other": 651},
  "samples": [
    {"line": 42, "reason": "exception", "text": "@@||example.com^"}
  ]
}
```

- `total_lines` menghitung baris bukan komentar dan bukan kosong.
- `total_lines = accepted_block + jumlah semua skipped`.
- `accepted_block` menghitung baris valid, termasuk domain duplikat; `blocked` menyimpan domain unik.
- Contoh maksimal 20 per laporan.

## Perintah Dashboard

| Perintah | Input | Output |
|---|---|---|
| `preview_filter_import` | Path | Laporan dan ukuran |
| `apply_filter_import` | Path, nama, opsi ganti | Langganan |
| `list_filter_subscriptions` | - | Ringkasan |
| `set_filter_subscription_enabled` | ID, bool | Status |
| `delete_filter_subscription` | ID | Status |

## Penyimpanan

- Satu berkas `filter-<id>.json` per langganan, dengan `version` skema 1.
- `hash` memakai format `sha256:<hex>`.
- Tulis atomik: berkas sementara, fsync, rename.
- Berkas rusak tidak menghapus langganan lain.
- Hapus langganan menghapus berkasnya.

## Payload `/rules`

- Tidak ada kunci baru.
- `blocked_domains` memuat hasil efektif terurut.
- Tidak ada domain yang dihapus karena baris `@@`.
- Ukuran serialisasi dilaporkan di dashboard bila > 1 MiB.
