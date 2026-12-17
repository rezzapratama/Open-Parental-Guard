# Contract: Sync Wire

Tambahan record pada sinkronisasi agen anak dan dashboard orang tua. Envelope dan autentikasi mengikuti wire yang sudah ada.

## Envelope

```json
{
  "v": 1,
  "kind": "blocked_event",
  "id": "uuid",
  "child_id": "uuid",
  "ts": "2026-12-18T10:00:00Z",
  "payload": {}
}
```

## Jenis Record

| Kind | Payload minimal |
|---|---|
| `blocked_event` | `package_id`, `category`, `action_taken` |
| `usage` | `package_id`, `date`, `foreground_sec`, `unlocks` |
| `notification_meta` | `package_id`, `category`, `title_redacted`, `body_redacted`, `posted_at` |
| `communication_meta` | `type`, `direction`, `occurred_at`, `duration_sec?`, `content_opt_in` |
| `remote_session` | `type`, `state`, `started_at?`, `ended_at?`, `termination_reason?` |
| `consent` | `kind`, `granted_at`, `revoked_at?` |
| `alert` | `type`, `severity`, `created_at` |
| `location` | `lat`, `lon`, `accuracy_m`, `permission_state`, `captured_at` |
| `location_history` | `lat`, `lon`, `accuracy_m`, `recorded_at`, `trip_id?` |
| `sos` | `delivery_state`, `created_at`, `delivered_at?` |
| `data_usage` | `package_id`, `network_type`, `rx_bytes`, `tx_bytes`, `period_start`, `period_end` |
| `keyword_rule` | `keyword`, `category`, `target_apps`, `enabled` |
| `keyword_match` | `rule_id`, `package_id`, `kind`, `occurred_at`, `evidence_id?` |
| `chat_evidence` | `match_id`, `consent_id`, `captured_at`, `expires_at` |
| `call_block_rule` | `list_type`, `number`, `is_spam`, `enabled` |
| `call_block_attempt` | `number`, `channel`, `occurred_at` |

## Batas

- Maksimal 64 KB per record.
- Maksimal 500 record per batch.
- Tidak ada URL lengkap.
- Tidak ada isi pesan mentah.
- `chat_evidence` hanya mengirim metadata; blob tangkapan layar tidak dikirim di wire ini.
- `number` hanya dikirim bila sudah terotorisasi dan terenkripsi sesuai pairing.
- Tidak ada kredensial atau path lokal sensitif.
- `title_redacted` dan `body_redacted` sudah melewati redaksi.
- Nomor darurat tidak pernah menjadi `call_block_rule` aktif.

## Semantik

- Batch memiliki `batch_id` dan `ack` dari penerima.
- Record dihapus dari antrean agen setelah `ack`.
- Pengiriman ulang memakai `id` yang sama agar idempoten.
- Record yang lebih tua dari 30 hari dibuang sebelum dikirim.
- Versi yang tidak dikenal ditolak dengan `unsupported_version`, bukan diproses sebagian.
- Koneksi memakai enkripsi dan autentikasi pairing yang ada.

## Error

`unauthorized`, `invalid_payload`, `unsupported_version`, `too_large`, `rate_limited`, `storage_full`.
