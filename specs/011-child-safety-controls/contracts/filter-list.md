# Contract: Filter List

## Format Impor

Teks UTF-8 dengan satu entri per baris.

```text
# komentar
example.com
ads.example.net
```

Aturan:
- Baris kosong dan baris yang diawali `#` diabaikan.
- Baris boleh berisi domain polos atau `0.0.0.0 domain`.
- Wildcard hanya bentuk `*.example.com`.
- Panjang domain maksimal 253 karakter.
- Maksimal 5.000.000 entri per daftar.
- Maksimal 50 MB per daftar.
- Domain dinormalisasi ke huruf kecil dan tanpa titik akhir.
- Entri yang tidak valid dilaporkan, bukan dihentikan diam-diam.

## Kategori

| Kategori | Wajib | Arti |
|---|---|---|
| `adult` | Ya | Konten porno atau usia dewasa |
| `ads` | Ya | Iklan |
| `tracker` | Tidak | Pelacakan |

## Precedence

1. Allowlist orang tua
2. Blokir eksplisit orang tua
3. Kategori `adult`
4. Kategori `ads`
5. Kategori `tracker`
6. Default izin

## Pembaruan

- Daftar pihak ketiga diimpor pengguna. Repo tidak membundelnya.
- Checksum SHA-256 dihitung saat impor.
- Pembaruan ditulis ke berkas sementara, divalidasi, lalu diganti secara atomik.
- Bila pembaruan gagal, daftar terakhir yang valid tetap dipakai.
- Bila tidak ada daftar sama sekali, agen memblokir akses web dan memberi alert.

## Hasil

`FilterImportReport` berisi jumlah valid, jumlah tidak valid, kategori, checksum, dan ukuran. Laporan tidak memuat isi daftar.

## Daftar Kata Kunci

Daftar kata kunci dikelola lokal di `KeywordRule`. Ia bukan daftar filter web dan tidak memakai format impor ini. Isi pesan atau hasil pencocokan tidak dikirim ke luar perangkat.
