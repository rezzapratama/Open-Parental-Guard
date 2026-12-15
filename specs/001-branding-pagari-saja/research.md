# Research: Branding Pagari Saja

## 1. Arah simbol

**Keputusan**: Bunga tumbuh di balik pagar, tanpa perisai atau gembok.

**Alasan**: Nama "Pagari Saja" memuat ide pagar. Bunga menambah makna merawat. Kategori parental control penuh perisai dan gembok.

**Alternatif ditolak**: Perisai, gembok, mata, siluet anak, robot, gradien glow.

## 2. Palet

**Keputusan**: Varian A "Taman" dengan nilai aksesibel: #1F6B45, #5E8A45, #B83E30, #F6C453, latar #F7F2E8. Teks wordmark: #111111 dan #D01717.

**Alasan**: Tiga warna tambahan sesuai permintaan. Kontras kelopak 4,99:1, daun 3,62:1, pagar 5,8:1, dan teks merah 4,93:1.

**Alternatif ditolak**: Varian B (kelopak kuning, kontras 1,45:1). Varian C (reversed, hanya untuk latar gelap). Terracotta #B83E30 untuk teks (lolos, tetapi tidak dipilih).

## 3. Ukuran kecil

**Keputusan**: Favicon memakai potongan satu warna. App icon memakai versi berwarna.

**Alasan**: Multi-warna menyatu di bawah 24 px. Warna tetap penting pada ikon 180 px ke atas.

**Alternatif ditolak**: Satu varian untuk semua ukuran.

## 4. Path web

**Keputusan**: Path relatif dan `start_url: "."`.

**Alasan**: Domain belum ada. Deploy subfolder seperti GitHub Pages tetap benar.

**Alternatif ditolak**: Path absolut `/icon-192.png`.

## 5. Metadata absolut

**Keputusan**: OG dan JSON-LD memakai placeholder `SITE_URL`.

**Alasan**: Keduanya mensyaratkan URL absolut. Mengisi URL palsu berisiko masuk produksi.

**Alternatif ditolak**: Memakai `example.com`.
