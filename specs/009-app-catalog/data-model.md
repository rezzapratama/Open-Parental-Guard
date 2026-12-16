# Data Model: Katalog Aplikasi dan Blokir per Kategori

## Tipe Rust

```rust
pub enum AppCategory { Social, Video, Games, Messaging, Education, Other }

pub struct AppCatalogEntry {
    pub id: String,
    pub name: String,
    pub category: AppCategory,
    pub domains: Vec<String>,
}

pub struct AppCatalog {
    pub version: u32,
    pub entries: Vec<AppCatalogEntry>,
}

pub struct AppSelection {
    pub blocked_apps: Vec<String>,
    pub blocked_categories: Vec<AppCategory>,
}

pub struct DomainMatch {
    pub host: String,
    pub app_id: Option<String>,
    pub category: Option<AppCategory>,
    pub matched_domain: Option<String>,
}
```

## Validasi

| Aturan | Batas |
|---|---|
| ID | `[a-z0-9-]`, 1-64 karakter |
| Nama | 1-64 karakter, bukan spasi kosong |
| Kategori | Enum tertutup |
| Domain | Lolos `normalize_domain`, bukan IP |
| Jumlah aplikasi | Maks 500 |
| Domain per aplikasi | Maks 200 |
| Ukuran berkas JSON | Maks 2 MiB |

## JSON Katalog

```json
{
  "version": 1,
  "entries": [
    {
      "id": "tiktok",
      "name": "TikTok",
      "category": "social",
      "domains": ["tiktok.com", "tiktokcdn.com"]
    }
  ]
}
```

## JSON Pilihan

```json
{
  "blocked_apps": ["tiktok"],
  "blocked_categories": ["games"]
}
```

## Hubungan

- `AppCatalog` 1 --- * `AppCatalogEntry`.
- `AppSelection` * --- * `AppCatalogEntry` lewat ID.
- `DomainMatcher` 1 --- * domain dari `blocked_domains` dan hasil perluasan.
- `DomainMatch` 0..1 --- 1 `AppCatalogEntry`.

## Penyimpanan Dashboard

- Pilihan mentah (`AppSelection`) disimpan di `app-selection.json`.
- Katalog kustom disimpan di `custom-apps.json`; katalog bawaan tertanam di `opg-core`.
- Setiap tulisan atomik: berkas sementara, fsync, rename.

## Aturan Deterministik

1. Normalisasi domain sebelum menyimpan.
2. Buang duplikat domain dalam satu aplikasi.
3. Cocokkan host dan setiap sufiks label. Ambil domain terpanjang.
4. Bila panjang sama, pilih ID aplikasi leksikografis terkecil.
5. Perluasan pilihan menghasilkan himpunan, lalu diurutkan.
6. Gabungkan dengan `blocked_domains` manual. Buang duplikat.
