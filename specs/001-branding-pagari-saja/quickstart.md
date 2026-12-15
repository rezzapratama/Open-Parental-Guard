# Quickstart: Branding Pagari Saja

## Memakai aset sekarang

1. Salin isi `docs/branding/pagari-saja/web/` ke root situs.
2. Tempel isi `head-snippet-relative.html` ke `<head>`.
3. Jangan blok `favicon.ico` di `robots.txt`.

## Memakai aset berwarna

- Simbol umum: `color/pagari-saja-symbol-taman.svg`.
- App icon: `color/app-icon-taman.svg`.
- Ikon maskable: `color/maskable-taman.svg`.

## Ukuran dan latar

- 16 px: `pagari-saja-symbol-small.svg`, satu warna.
- Latar gelap: `pagari-saja-symbol-reversed.svg`.
- Latar terang: `color/pagari-saja-symbol-taman.svg`.

## Setelah domain tersedia

1. Ganti `SITE_URL` di `head-seo-snippet.html` dan `organization.jsonld.example`.
2. Ganti nama file contoh menjadi `organization.jsonld`.
3. Pasang OG image `og-taman.png` di root situs.
4. Uji pratinjau tautan dan validator JSON-LD.

## Verifikasi ulang

```bash
python3 /Users/mac/.config/opencode/skills/logo-design/scripts/svg_audit.py docs/branding/pagari-saja/color/pagari-saja-symbol-taman.svg
```

Gunakan audit SVG dari skill `logo-design` bila simbol diubah.
