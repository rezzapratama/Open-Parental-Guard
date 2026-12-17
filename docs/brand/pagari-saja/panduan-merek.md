# Pagari Saja - panduan simbol

Versi 2, 2026-12-16. Simbol dan lockup nama.

Path aset relatif terhadap root repositori. Semua aset berada di `assets/brand/pagari-saja/`.

## 1. Arti

Pagar sejajar: dua orang tua yang berdiri setara. Bunga: anak. Batang: tumbuh kembang. Pagar: batas aman, bukan kurungan.

## 2. Warna

Final: varian A "Taman".

| Bagian | Nama | HEX |
|---|---|---|
| Pagar dan batang | Hijau Tumbuh | #1F6B45 |
| Daun | Hijau Daun | #5E8A45 |
| Kelopak | Terracotta | #B83E30 |
| Pusat bunga | Marigold | #F6C453 |
| Latar terang | Krem | #F7F2E8 |

Kontras kelopak ke krem 4,99:1. Kontras pagar ke krem 5,8:1. Kontras daun ke krem 3,62:1. Kontras pusat ke kelopak 3,43:1.

Versi reversed: latar #1F6B45, pagar dan pusat #F7F2E8, kelopak #F6C453, daun #A3C585.

Versi satu warna tetap wajib untuk 16 px dan cetak satu warna.

## 2b. Lockup nama

- File: `assets/brand/pagari-saja/lockups/pagari-saja-lockup-riang.svg`.
- Tipografi: Baloo 2 SemiBold, sudah di-outline menjadi path.
- "Pagari": #111111. "Saja": #D01717.
- Arti: hitam adalah batas yang jelas; merah adalah energi anak.
- Lebar minimum: 320 px. Di README: 640 px.
- Alt text: "Pagari Saja".

## 2c. Logo kombinasi dan ikon

- Logo kombinasi final: `assets/brand/pagari-saja/lockups/kombinasi/pagari-saja-lockup-kombinasi.svg`. Huruf i menjadi tanaman: batang hijau, bunga 43% lebih besar, teks 72,9%.
- Varian: `-reversed.svg` untuk latar gelap, `-mono.svg` untuk satu warna, PNG 640/1280/1920, dan `assets/brand/pagari-saja/web/og-kombinasi.png` 1200x630.
- Ikon aplikasi, favicon, dan logo dasbor: simbol saja, tanpa teks. File di `assets/brand/pagari-saja/web/` dan `assets/brand/pagari-saja/pagari-saja-symbol*.svg`.
- Jangan menaruh wordmark di kanvas persegi atau di dalam ikon.

## 3. Ruang kosong

Sisakan minimal 0,25 kali tinggi simbol di setiap sisi. Jangan letakkan teks atau elemen lain di dalam ruang itu.

## 4. Ukuran minimum

- Master: 24 px.
- 16 px: pakai `pagari-saja-symbol-small.svg`.
- Favicon memakai potongan kecil.

## 5. Latar yang disetujui

- Taman di krem.
- Reversed di hijau Tumbuh.
- Hitam di putih.

## 6. Jangan

- Regangkan atau ubah rasio.
- Putar simbol.
- Ganti warna di luar palet.
- Tambah gradien, bayangan, atau glow.
- Tambah teks ke dalam simbol.
- Potong bunga atau pagar.

## 7. Aset

- `assets/brand/pagari-saja/pagari-saja-symbol.svg` - master hitam.
- `assets/brand/pagari-saja/pagari-saja-symbol-small.svg` - potongan 16 px.
- `assets/brand/pagari-saja/pagari-saja-symbol-reversed.svg` - krem untuk latar gelap.
- `assets/brand/pagari-saja/color/pagari-saja-symbol-taman.svg` - simbol final berwarna.
- `assets/brand/pagari-saja/color/app-icon-taman.svg` - app icon persegi.
- `assets/brand/pagari-saja/color/maskable-taman.svg` - ikon maskable.
- `assets/brand/pagari-saja/lockups/pagari-saja-lockup-riang.svg` - lockup nama final.
- `assets/brand/pagari-saja/lockups/kombinasi/` - logo kombinasi final: SVG penuh warna, reversed, mono, dan PNG 640/1280/1920.
- `docs/brand/pagari-saja/kontras-wcag.md` - catatan kontras dan sumber.
- `assets/brand/pagari-saja/web/` - favicon, app icon, manifest, OG image, snippet metadata.
- `assets/brand/pagari-saja/web/head-snippet-relative.html` - tempel ke `<head>` tanpa domain.
- `assets/brand/pagari-saja/web/head-seo-snippet.html` - tempel setelah `SITE_URL` diisi.
- `assets/brand/pagari-saja/web/organization.jsonld.example` - isi `SITE_URL` lalu sisipkan.

## 8. Metadata

- Alt text: "Simbol Pagari Saja: bunga tumbuh di balik pagar".
- `og:image` default: `og-taman.png`.
- Ganti `SITE_URL` dengan domain asli sebelum publikasi.
- Jangan blok favicon di `robots.txt`.
