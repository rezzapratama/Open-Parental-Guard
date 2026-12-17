# Impor Daftar Filter

Dashboard menerima berkas daftar filter domain dari komputer pengguna. Berkas
disimpan terenkripsi di penyimpanan dashboard. Agen anak hanya menerima daftar
domain lewat payload `/rules` yang sudah ada.

## Sintaks yang diterima

- Komentar: baris yang diawali `!` atau `#`.
- `||example.com^`
- `0.0.0.0 example.com`, `127.0.0.1 example.com`, atau `:: example.com`
- `example.com` polos

Bentuk lain dilewati dan dihitung per alasan. Baris `@@` dilaporkan sebagai
`exception`. Baris `@@` tidak membuka domain apa pun di versi ini.

## Batas

| Aturan | Batas |
|---|---|
| Ukuran satu berkas | 8 MiB |
| Panjang satu baris | 4.096 karakter |
| Langganan tersimpan | 8 |
| Domain blokir per langganan | 250.000 |
| Domain efektif total | 300.000 |
| Contoh baris per laporan | 20 |

Berkas yang melewati batas ditolak penuh. Sistem tidak memotong daftar diam-diam.

## Perilaku

- Domain dinormalisasi dan dideduplikasi. Setiap baris valid tetap dihitung.
- Domain efektif adalah gabungan blokir manual, katalog aplikasi, dan langganan aktif.
- Langganan nonaktif tidak ikut. Tidak ada langganan yang dapat menghapus domain.
- Impor dengan hash berkas yang sama ditolak, kecuali pengguna memilih ganti.
- Dashboard menampilkan ukuran payload `/rules` bila melebihi 1 MiB.

## Katalog aplikasi

Katalog aplikasi menambah domain ke daftar blokir berdasarkan aplikasi atau
kategori, bukan berkas.

- Centang kategori (mis. `social`, `video`, `games`) atau blokir satu aplikasi
  lewat paketnya (mis. `com.example.app`).
- Semua domain milik aplikasi atau kategori itu ikut diblokir.
- Membatalkan centang melepas domain katalog itu. Blokir manual dan langganan
  tetap berlaku.
- Daftar aplikasi yang diblokir tampil di bagian "Blocked apps" pada dashboard.

## Penyimpanan

Satu langganan disimpan sebagai metadata `filter-<id>.json` dan potongan domain
`filter-<id>.d<generasi>.<n>.json`. Potongan diperlukan karena satu record
penyimpanan terenkripsi dibatasi 64 KiB. Generasi baru ditulis sebelum metadata
diganti, lalu potongan lama dihapus.
