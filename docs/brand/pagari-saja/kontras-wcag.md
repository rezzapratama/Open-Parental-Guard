# Warna wordmark: brutalisme playful dan aksesibilitas

## Referensi

- Awwwards, koleksi neo-brutalism: palet yang dipakai mencakup merah, oranye, kuning, lime, biru, dan ungu. Brutalisme tidak terikat satu hue. https://www.awwwards.com/websites/neo-brutalism/
- W3C, WCAG 2.2 SC 1.4.3 Contrast (Minimum): 4,5:1 untuk teks normal, 3:1 untuk teks besar. Logotype dikecualikan. https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum.html
- W3C, WCAG 2.2 SC 1.4.11 Non-text Contrast: 3:1 untuk objek grafis yang diperlukan untuk memahami isi. https://www.w3.org/WAI/WCAG22/Understanding/non-text-contrast.html
- Wikipedia, Color psychology: preferensi warna bervariasi antarorang dan antarbudaya. Makna warna bersifat asosiatif, bukan universal. https://en.wikipedia.org/wiki/Color_psychology
- Skill industrial-brutalist-ui: acuan palet #111111, #F4F4F0, dan #E61919.

## Palet simbol

| Peran | HEX | Arti |
|---|---|---|
| Hijau utama: pagar, batang | #1F6B45 | Aman dan tumbuh |
| Hijau daun | #5E8A45 | Tumbuh kembang |
| Terracotta: kelopak | #B83E30 | Kehangatan keluarga |
| Marigold: pusat bunga | #F6C453 | Keceriaan anak |
| Krem: latar | #F7F2E8 | Terbuka, tanpa permukaan tersembunyi |

## Palet teks wordmark

| Peran | HEX | Arti |
|---|---|---|
| Carbon ink: "Pagari" | #111111 | Batas yang jelas, keterbacaan |
| Hazard red: "Saja" (final) | #D01717 | Energi dan keberanian, dipakai hemat |

## Hasil uji

| Pasangan | Rasio | Ambang | Status |
|---|---|---|---|
| #1F6B45 di #F7F2E8 | 5,80:1 | 4,5 | Lolos |
| #B83E30 di #F7F2E8 | 4,99:1 | 4,5 | Lolos |
| #5E8A45 di #F7F2E8 | 3,62:1 | 3,0 | Lolos |
| #F6C453 di #B83E30 | 3,43:1 | 3,0 | Lolos |
| #111111 di #F7F2E8 | 16,92:1 | 4,5 | Lolos |
| #D01717 di #F7F2E8 | 4,93:1 | 4,5 | Lolos |
| #F7F2E8 di #1F6B45 (reversed) | 5,80:1 | 4,5 | Lolos |
| #F6C453 di #1F6B45 (aksen reversed) | 3,98:1 | 3,0 | Lolos |

## Nilai sebelumnya

| Pasangan | Rasio | Ambang | Status |
|---|---|---|---|
| #D95F43 di #F7F2E8 | 3,32:1 | 4,5 | Gagal untuk teks |
| #6A994E di #F7F2E8 | 3,00:1 | 3,0 | Tepat di batas |
| #E61919 di #F7F2E8 | 4,17:1 | 4,5 | Gagal untuk teks |
| #B83E30 di #F7F2E8 | 4,99:1 | 4,5 | Lolos, tetapi tidak dipilih |

## Keputusan

- Teks final: "Pagari" #111111, "Saja" #D01717.
- Merah #E61919 digelapkan menjadi #D01717 agar lolos 4,5:1.
- Terracotta #B83E30 tetap dipakai untuk kelopak, bukan teks.
- Daun memakai #5E8A45. Pusat bunga tetap #F6C453.
- Merah hazard disimpan untuk peringatan di antarmuka, bukan untuk dekorasi.
- Warna bukan satu-satunya pembeda. Bentuk tetap terbaca dalam satu warna.
