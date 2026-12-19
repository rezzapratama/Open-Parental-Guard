> Catatan historis: path di dokumen ini adalah keadaan sebelum pemindahan. Peta lama → baru: specs/PATH-HISTORY.md.

# Quickstart: Branding Pagari Saja

## Memakai aset sekarang

1. Salin isi `assets/brand/pagari-saja/web/` ke root situs.
2. Tempel isi `head-snippet-relative.html` ke `<head>`.
3. Jangan blok `favicon.ico` di `robots.txt`.

## Memakai aset berwarna

- Simbol umum: `assets/brand/pagari-saja/color/pagari-saja-symbol-taman.svg`.
- App icon: `assets/brand/pagari-saja/color/app-icon-taman.svg`.
- Ikon maskable: `assets/brand/pagari-saja/color/maskable-taman.svg`.

## Ukuran dan latar

- 16 px: `assets/brand/pagari-saja/pagari-saja-symbol-small.svg`, satu warna.
- Latar gelap: `assets/brand/pagari-saja/pagari-saja-symbol-reversed.svg`.
- Latar terang: `assets/brand/pagari-saja/color/pagari-saja-symbol-taman.svg`.

## Setelah domain tersedia

1. Ganti `SITE_URL` di `head-seo-snippet.html` dan `organization.jsonld.example`.
2. Ganti nama file contoh menjadi `organization.jsonld`.
3. Pasang OG image `og-taman.png` di root situs.
4. Uji pratinjau tautan dan validator JSON-LD.

## Verifikasi ulang

```bash
python3 scripts/brand/svg_audit.py assets/brand/pagari-saja/color/pagari-saja-symbol-taman.svg
```

Gunakan audit SVG dari skill `logo-design` bila simbol diubah.
