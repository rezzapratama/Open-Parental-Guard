# Data Model: Impor Filter List

## Tipe Rust

```rust
pub struct FilterSubscription {
    pub id: String,
    pub version: u32,
    pub name: String,
    pub source_label: String,
    pub imported_at_ms: u64,
    pub hash: String,
    pub enabled: bool,
    pub blocked: Vec<String>,
    pub report: ImportReport,
}

pub struct ImportReport {
    pub total_lines: u32,
    pub accepted_block: u32,
    pub skipped: SkippedCounts,
    pub samples: Vec<ImportSample>,
}

pub struct SkippedCounts {
    pub exception: u32,
    pub cosmetic: u32,
    pub regex: u32,
    pub wildcard: u32,
    pub options: u32,
    pub path: u32,
    pub ip_rule: u32,
    pub invalid_domain: u32,
    pub too_long: u32,
    pub other: u32,
}

pub struct ImportSample {
    pub line: u32,
    pub reason: String,
    pub excerpt: String,
}
```

## Batas

| Aturan | Batas |
|---|---|
| Ukuran berkas | 8 MiB |
| Nama langganan | 1-64 karakter |
| Label sumber | 0-255 karakter |
| Panjang baris | 4.096 karakter |
| Langganan | 8 |
| Domain blokir per langganan | 250.000 |
| Domain efektif total | 300.000 |
| Contoh baris laporan | 20 |

## JSON Langganan

```json
{
  "id": "flt_01",
  "version": 1,
  "name": "Daftar keluarga",
  "source_label": "berkas lokal",
  "imported_at_ms": 1765000000000,
  "hash": "sha256:...",
  "enabled": true,
  "blocked": ["ads.example.com"],
  "report": {
    "total_lines": 2,
    "accepted_block": 1,
    "skipped": {"exception": 1}
  }
}
```

`version` skema saat ini 1. Saat serialisasi, field `skipped` bernilai nol dan
`samples` kosong dihilangkan.

## Komputasi Efektif

```
efektif = blokir_manual
        ∪ katalog_aplikasi
        ∪ ( ⋃ langganan_aktif: blocked )
```

Aturan:
1. Hanya langganan aktif yang ikut.
2. Tidak ada langganan yang dapat menghapus domain dari himpunan lain.
3. Hasil akhir diurutkan dan dideduplikasi.
4. Baris `@@` tidak masuk `blocked` dan tidak membuka domain.

## Hubungan

- `FilterSubscription` 1 --- 1 `ImportReport`.
- `FilterSubscription` 1 --- * domain blokir.
- `EffectiveDomainSet` * --- * `FilterSubscription`.
