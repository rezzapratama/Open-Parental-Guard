# Kontrak: JSON Katalog dan Perilaku `/rules`

## Berkas Katalog

- Ekstensi: `.json`.
- Encoding: UTF-8. BOM diterima dan dibuang.
- Root: objek dengan `version` (integer ≥ 1) dan `entries` (array).
- `entries` kosong valid.
- Kunci asing diabaikan.
- Entri tidak valid menolak seluruh berkas.

## Normalisasi Domain

1. Trim spasi.
2. Hapus skema, path, query, fragmen, kredensial, dan port.
3. Lowercase dan hapus titik akhir.
4. Tolak IP literal dan karakter non-ASCII.
5. Tolak domain lebih dari 253 karakter.

## Perilaku `/rules`

```json
{
  "blocked_packages": [],
  "time_limits": {},
  "blocked_domains": ["example.com", "tiktok.com", "tiktokcdn.com"],
  "keywords": [],
  "call_rules": {"blocked": [], "allowed": [], "allowed_only": false},
  "capabilities": {},
  "downtime": [],
  "always_allowed": []
}
```

- `blocked_domains` adalah gabungan domain manual dan hasil perluasan pilihan aplikasi.
- Isi `blocked_domains` unik dan terurut.
- ID aplikasi yang tidak ditemukan diabaikan. Dashboard menampilkan peringatan.
- Kunci baru tidak ditambahkan ke wire di 009.

## Perintah Dashboard

| Perintah | Input | Output |
|---|---|---|
| `list_apps` | - | Entri katalog |
| `save_custom_app` | Entri | Entri tersimpan |
| `delete_custom_app` | ID | Status |
| `get_app_selection` | - | Pilihan blokir |
| `set_app_selection` | Pilihan | Status |
| `export_app_catalog` | - | JSON |
| `import_app_catalog` | JSON | Ringkasan atau error |

`import_app_catalog` mengganti katalog kustom. Katalog bawaan tetap. ID duplikat, di dalam berkas atau dengan katalog bawaan, menolak seluruh berkas. Versi skema yang tidak dikenal ditolak.

## Kompatibilitas

- Payload lama tanpa kunci katalog tetap valid.
- Versi agen lama mengabaikan kunci baru bila kelak ditambahkan.
- Berkas katalog versi lebih tinggi ditolak bila skema tidak dikenal.
