> Catatan historis: path di dokumen ini adalah keadaan sebelum pemindahan. Peta lama → baru: specs/PATH-HISTORY.md.

# Research: Impor Filter List

Tanggal: 2026-12-16. Keputusan didasarkan pada kode di cabang ini dan sumber publik yang disebut.

## Konteks

Orang tua ingin memakai daftar filter komunitas, misalnya daftar iklan atau daftar konten dewasa, tanpa menempel satu per satu domain. Fitur ini pelengkap katalog aplikasi 009. Tujuan utama tetap perlindungan parental.

## Bukti dari pagari

- `opg-core/src/policy/matcher.rs:38-50`: `match_blocked_domain` memindai seluruh daftar secara linear dan mengalokasikan string per entri.
- `opg-core/src/policy/mod.rs:70-73`: `PolicyEngine::check_domain` mengkloning daftar blokir pada setiap kueri DNS.
- `opg-core/src/webfilter/domain.rs:10-36`: `normalize_domain` hanya menerima ASCII, menolak IP literal, dan membatasi 253 karakter.
- `specs/005-web-filter-domain-history/research.md`: DoH, QUIC, resolver hardcoded, dan IP literal sudah tercatat sebagai batas filter DNS.
- `desktop-dashboard/src-tauri/src/sync.rs:1363-1403`: payload `/rules` adalah JSON daftar string.

## Bukti dari sumber filter

- `AdguardTeam/AdguardSDNSFilter`, `Filters/filter.txt`: 206.623 aturan dan 5.051.495 byte. Rincian: 205.736 sederhana `||domain^`, 216 pengecualian `@@`, 671 aturan lain (wildcard, regex, IP).
- Lisensi `AdguardSDNSFilter` dan `AdguardFilters`: GPL-3.0.
- `AdguardTeam/AdguardFilters` tidak berisi filter keluarga atau parental. Hanya template issue NSFW.
- `hagezi/dns-blocklists` README: daftar NSFW 101.913 domain. Lisensi GPL-3.0.

## Keputusan

1. **Hanya impor berkas lokal di v1.** Tanpa unduh URL. Alasan: lisensi, keamanan sumber, dan ukuran. Pengguna bertanggung jawab atas berkas yang dipilih.
2. **Subset sintaks domain saja.** Diterima: `||domain^`, baris hosts (`0.0.0.0 domain`, `127.0.0.1 domain`, `:: domain`), dan domain polos. Ditolak dan dilaporkan: `@@` pengecualian, regex, wildcard, `$opsi`, cosmetic, aturan path, aturan IP.
3. **Pengecualian `@@` tidak diterapkan di v1.** Alasan: pengecualian daftar pihak ketiga dapat membuka domain yang justru harus dilindungi. Hanya 216 baris di AdGuard DNS. Daftar parental/NSFW hampir tanpa pengecualian. Spec berikutnya wajib mendefinisikan presedensi sebelum fitur ini dihidupkan.
4. **Kompilasi dilakukan di dashboard.** `/rules` tetap berisi `blocked_domains` efektif. Wire agen tidak berubah.
5. **Matcher terkompilasi wajib.** Bergantung pada `DomainMatcher` dari 009. Pemeriksaan O(jumlah label), bukan O(jumlah aturan).
6. **Tidak membundel daftar berlisensi GPL.** Repo tidak menyimpan berkas pihak ketiga.
7. **Batas awal:** 8 langganan, 8 MiB per berkas, 4.096 karakter per baris, 250.000 domain blokir per langganan, 300.000 domain efektif total. Angka ini penjaga keamanan, bukan hasil benchmark. Ukur sebelum menaikkan.
8. **Pratinjau sebelum aktifkan.** Dashboard menampilkan ringkasan dan contoh domain.

## Alternatif yang ditolak

- Terapkan `@@` sebagai allowlist di v1: membuka akses tanpa model presedensi yang terbukti. Bertentangan dengan tujuan parental.
- Pengecualian domain persis saja: tidak menang atas blokir domain induk. Semantik menyesatkan.
- Mesin Adblock penuh: terlalu besar untuk filter DNS.
- Bundel AdGuard DNS filter: GPL-3.0 dan tujuan iklan, bukan parental.
- Unduh otomatis dari URL: lisensi dan keandalan belum ditinjau.
- Atribusi UID per soket: di luar cakupan filter DNS.

## Asumsi lisensi

Impor berkas oleh pengguna dianggap penggunaan data pengguna, bukan distribusi oleh Pagari. Ini asumsi, bukan keputusan hukum. Tinjauan lisensi diperlukan sebelum menambah unduhan otomatis atau membundel daftar.

## Risiko

- False positive dari daftar iklan. Mitigasi: pratinjau, nonaktif per langganan, dan blokir manual terpisah.
- Ukuran payload. Mitigasi: batas, pengukuran, laporan ukuran di UI.
- Daftar basi. Mitigasi: metadata `imported_at_ms`, `hash`, dan impor ulang manual.
- Sintaks yang dilewati diam-diam. Mitigasi: laporan hitungan per alasan.
- Pengecualian yang hilang membuat situs rusak. Mitigasi: laporan `exception` yang terlihat. Jangan diam-diam membuka akses.

## Hasil pengukuran (2026-12-17)

Lingkungan: macOS arm64, Rust 1.100.1, profil `--release`, mesin pengembang.
Uji: `matcher_scales_to_200k_entries` di `opg-core/src/policy/matcher.rs`.

- Bangun `DomainMatcher` dari 200.000 domain: **31,8-33,5 ms**.
- 10.000 lookup pada host bersarang: **1,14-1,26 ms**, sekitar **114-126 ns per lookup**. Target SC-004 di bawah 1 ms per domain. Lulus dengan margin besar.
- Memori matcher: tabel `HashSet` 5.505.024 byte, string domain 4.288.890 byte, total sekitar **9,8 MB**.
- RSS proses uji penuh 33,9 MB; angka itu termasuk runtime tes, bukan hanya matcher.

Catatan: angka ini untuk 200.000 domain, bukan batas langganan 250.000 atau total efektif 300.000. Ulangi bila batas dinaikkan.

## Hasil benchmark 206.000 aturan (2026-12-17)

Lingkungan: macOS arm64, Rust 1.100.1, profil `--release`.
Uji: `imports_206k_adguard_rules` di `opg-core/src/webfilter/filterlist.rs`.
Masukan: 206.000 baris `||ads<i>.example.com^`, 5.038.890 byte.

- Parse, normalisasi, dan dedupe: **64,5-70,5 ms**.
- Bangun `DomainMatcher`: **27,4-35,7 ms**.
- 10.000 lookup: **1,38-1,99 ms**, sekitar **137-199 ns per lookup**.
- Payload JSON `blocked`: **4.832.891 byte (4,6 MiB)**.
- RSS proses uji penuh: 46 MB; angka itu termasuk runtime tes.

Catatan: payload melewati 1 MiB, jadi dashboard menampilkan ukurannya (T024).
Jumlah domain 206.000 masih di bawah batas 250.000, dan berkas 5,0 MB di
bawah batas 8 MiB.
