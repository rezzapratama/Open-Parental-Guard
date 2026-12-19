> Catatan historis: path di dokumen ini adalah keadaan sebelum pemindahan. Peta lama → baru: specs/PATH-HISTORY.md.

# Data Model: Lokasi, Geofence, dan SOS

Semua tipe inti berada di `opg-core/src/location/model.rs` dengan atribut UniFFI
(`uniffi::Record` atau `uniffi::Enum`) mengikuti pola `opg-core/src/policy/model.rs`.

## Zone

Zona melingkar bernama milik satu pasangan perangkat.

| Field | Tipe | Aturan |
|---|---|---|
| `name` | `String` | Tidak kosong setelah trim, maksimal 64 karakter, unik per pasangan |
| `lat` | `f64` | -90 sampai 90 |
| `lon` | `f64` | -180 sampai 180 |
| `radius_m` | `f64` | > 0, maksimal 50.000 |

Validasi mengembalikan `LocationError::InvalidZone`. Dashboard menolak zona tidak valid
sebelum menyimpan. Ponsel mengabaikan zona tidak valid dari `/rules` dan mencatat satu
peringatan tanpa koordinat.

Zona disimpan dashboard sebagai record state `zones.json` (sudah ada). Bentuk JSON kabel
sama: `{"name","lat","lon","radius_m"}`.

## LocationFix

Satu pembacaan dari platform.

| Field | Tipe | Aturan |
|---|---|---|
| `lat` | `f64` | Rentang seperti Zone |
| `lon` | `f64` | Rentang seperti Zone |
| `accuracy_m` | `f64` | >= 0 |
| `time_ms` | `u64` | Waktu UTC milidetik |
| `trusted` | `bool` | false bila Android melaporkan mock location |

Di ponsel: `LocationTracker.lastFix`, dikirim di `/status` sebagai `location` (bentuk lama
`{lat, lon, accuracy_m, time}` dipertahankan; `trusted` menjadi kunci baru opsional).
Di dashboard: payload record `location`:

```json
{"token":"a1b2c3","lat":-6.2,"lon":106.8,"accuracy_m":12.0,"time":1765000000000,"trusted":true}
```

Retensi 7 hari (`RecordKind::Location`, `LOCATION_DAYS`).

## GeofenceState dan GeofenceEvent

`GeofenceState` menyimpan himpunan nama zona yang sedang didiami plus penanda sudah
di-seed. Bentuk JSON untuk antrean Android:

```json
{"seeded":true,"inside":["Sekolah","Rumah"]}
```

`evaluate(zones, fix) -> Vec<GeofenceEvent>`:

1. Bila belum `seeded`: isi `inside` dari `zones_containing`, set `seeded`, kembalikan kosong.
2. Untuk setiap zona: masuk bila jarak <= radius dan belum di `inside`; keluar bila
   jarak > radius + 25 dan ada di `inside`.
3. Zona yang dihapus dibuang dari `inside` tanpa peristiwa.

`GeofenceEvent`:

| Field | Tipe |
|---|---|
| `zone` | `String` |
| `entered` | `bool` |
| `time_ms` | `u64` |
| `token` | `String` (diisi dashboard dari token pairing, tidak dikirim ponsel) |

Di wire `/status`: `{"zone":"Sekolah","entered":true,"time":1765000000000}`.
Di dashboard: record `event` dengan payload `{"zone","entered","time","token"}`, dibatasi
200 perangkat terakhir. Dedupe memakai kunci `(token, zone, entered, time)`.

## SosAlert

| Field | Tipe | Aturan |
|---|---|---|
| `id` | `String` | UUID v4 acak, dibuat ponsel |
| `time_ms` | `u64` | Waktu UTC |
| `lat`, `lon` | `Option<f64>` | Fix terakhir bila ada |
| `status` | `SosStatus` | `Pending`, `Sent`, `Failed` |
| `channel` | `SosChannel` | `Data`, `Sms` |

Transisi status di ponsel:

```text
tekan SOS -> Pending (antre)
Pending -> Sent    bila push /status dijawab 200, atau SMS terkirim
Pending -> Failed  bila data dan SMS gagal; tetap di antrean
Failed  -> Pending pada siklus kirim berikutnya
```

`SosLimiter` menolak SOS baru dalam 60 detik sejak SOS terakhir diterima.

Dashboard menyimpan `sos-alerts.json` (maksimal 50, terbaru dulu). Dedupe berdasarkan `id`.
Banner menampilkan entri terbaru yang belum ditutup.

## EmergencyContact

| Field | Tipe | Aturan |
|---|---|---|
| `number` | `String` | Tidak kosong, minimal 6 digit, hanya angka, `+`, spasi, `-` |
| `label` | `String` | Opsional, maksimal 32 karakter |

Dikirim `/rules` sebagai `emergency_contact: "..."` (string nomor; label ditunda sampai UI
butuh). Dipakai hanya oleh SOS.

## Hubungan

```text
Zone 1 --- * GeofenceEvent   (per nama zona, dievaluasi lokal)
LocationFix 1 --- * GeofenceEvent  (waktu sampel pemicu)
SosAlert * --- 1 EmergencyContact (cadangan SMS)
SosAlert * --- 1 LocationFix      (opsional, fix terakhir)
```

Semua record terkait perangkat lewat `token` dari pairing. Tidak ada field baru di tabel
SQLite: record M5 memakai `RecordKind::Location` dan `RecordKind::Event` yang sudah ada.
