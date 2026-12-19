> Catatan historis: path di dokumen ini adalah keadaan sebelum pemindahan. Peta lama → baru: specs/PATH-HISTORY.md.

# Data Model: Filter Web dan Riwayat Domain

Tipe inti di `opg-core/src/webfilter/model.rs` dengan atribut UniFFI mengikuti pola
`opg-core/src/location/model.rs`.

## DnsQuestion

Hasil parse satu paket DNS.

| Field | Tipe | Aturan |
|---|---|---|
| `name` | `String` | Nama ternormalisasi, maksimal 253 karakter |
| `qtype` | `u16` | Tipe pertanyaan (A, AAAA, HTTPS, ...) |
| `id` | `u16` | ID transaksi dari paket asli |

Paket yang tidak dapat diparse tidak menghasilkan `DnsQuestion`; pemanggil meneruskannya apa adanya.

## WebVisit

Satu agregat kunjungan domain dari satu perangkat.

| Field | Tipe | Aturan |
|---|---|---|
| `domain` | `String` | Ternormalisasi, maksimal 253 karakter |
| `count` | `u32` | > 0, ditambah per kunjungan |
| `time_ms` | `u64` | Waktu kunjungan terakhir, UTC |

Wire `/status`:

```json
{"domain":"contoh.com","count":3,"time":1765000000000}
```

Dashboard menambahkan `token` dan menyimpannya sebagai:

```json
{"token":"a1b2c3","domain":"contoh.com","count":3,"time":1765000000000}
```

Record id: `domain:{token}:{domain}`. Agregat dikirim ulang hanya bila berubah; dashboard
memperbarui record yang sama alih-alih menambah baris baru. Retensi `RecordKind::Domain`
30 hari, dipangkas eksplisit setelah penulisan seperti lokasi.

## AggregateQueue (ponsel)

```json
{"contoh.com":{"count":3,"time":1765000000000}}
```

Maksimal 500 domain. Domain ke-501 membuang entri dengan `time` terlama. Antrean dikosongkan
setelah push status dijawab 200.

## WebStatus

Enum yang dilaporkan di `/status`:

| Nilai | Arti |
|---|---|
| `active` | TUN aktif dan filter berjalan |
| `consent_revoked` | Persetujuan VPN tidak ada |
| `paused_other_vpn` | `establish` gagal karena VPN lain atau izin |
| `off` | Kapabilitas web mati |

Dashboard menampilkannya apa adanya di kartu perangkat.

## WebHistorySetting

Bagian dari `Capabilities` yang dikirim lewat `/rules`:

| Field | Tipe | Default |
|---|---|---|
| `web` | `bool` | false |
| `web_history` | `bool` | false |

`web_history` hanya berlaku saat `web` true. Riwayat tidak ditulis bila salah satunya false.

## Hubungan

```text
DnsQuestion 1 --- * WebVisit      (setiap kueri DNS yang diizinkan)
BlockedDomain 1 --- * DnsQuestion (dicocokkan sebelum diteruskan)
WebVisit * --- 1 Capabilities    (hanya bila web dan web_history true)
WebVisit * --- 1 Storage record  (RecordKind::Domain, retensi 30 hari)
```

Tidak ada perubahan skema SQLite: M6 memakai `RecordKind::Domain` yang sudah ada.
