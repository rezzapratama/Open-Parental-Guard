# Contract: Remote Session

Protokol sesi kamera, mikrofon, dan layar lewat `opg-net`. Semua pesan memakai koneksi terenkripsi dari pairing yang sudah ada.

## Prasyarat

- Perangkat sudah dipasangkan.
- Kredensial orang tua sudah diverifikasi.
- `consent_id` tersedia bila mode senyap aktif.
- Hanya satu sesi aktif per perangkat anak.

## Urutan Pesan

```text
Parent                          Child
  |-- session.request ------------->|
  |<-- session.accepted ------------|  atau session.rejected
  |<-- stream.frame ---------------|
  |<-- stream.frame ---------------|
  |-- session.heartbeat ----------->|
  |<-- session.heartbeat_ack -------|
  |-- session.end ---------------->|
  |<-- session.ended -------------|
```

## Payload Minimal

| Message | Field |
|---|---|
| `session.request` | `session_id`, `kind`, `parent_id`, `consent_id?`, `camera_facing?`, `requested_at` |
| `session.accepted` | `session_id`, `media_format`, `max_duration_sec` |
| `session.rejected` | `session_id`, `reason_code` |
| `stream.frame` | `session_id`, `sequence`, `kind`, `camera_facing?`, `payload` |
| `session.heartbeat` | `session_id`, `sent_at` |
| `session.end` | `session_id`, `reason` |
| `session.ended` | `session_id`, `ended_at`, `bytes_sent`, `termination_reason` |

## Aturan

- `camera_facing` wajib untuk `kind` kamera. Nilai yang valid hanya `front` atau `back`.
- `max_duration_sec` maksimal 900 detik.
- Frame hanya dikirim selama sesi `active`.
- Payload tidak boleh memuat path lokal atau metadata perangkat.
- Tidak ada rekaman permanen secara bawaan.
- Indikator sistem operasi tidak boleh dinonaktifkan.
- Timeout heartbeat 15 detik mengakhiri sesi.
- Semua transisi dicatat di audit log.

## Penolakan

Reason code: `unauthorized`, `consent_required`, `busy`, `permission_denied`, `os_blocked`, `timeout`, `user_ended`.
