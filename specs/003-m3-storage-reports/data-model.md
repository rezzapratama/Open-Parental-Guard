# Data Model: Penyimpanan Lokal Terenkripsi (M3)

Tipe tinggal di `opg-core::storage`. Semua waktu adalah epoch milidetik UTC.
Nama jenis pada disk memakai `snake_case`.

## Tabel `records`

| Kolom | Tipe | Aturan |
|---|---|---|
| `id` | TEXT | Primary key. Panjang 1-128. Tidak kosong. |
| `kind` | TEXT | Salah satu: `event`, `report`, `location`, `domain`, `keyword`, `enforcement_failure`. |
| `device_id` | TEXT | Panjang 1-128. |
| `occurred_at_ms` | INTEGER | 0 sampai `u64::MAX` sebagai i64 positif. Maksimal 24 jam di masa depan. |
| `nonce` | BLOB | 24 byte acak. |
| `payload` | BLOB | Ciphertext XChaCha20-Poly1305. |

Indeks:

```sql
CREATE INDEX records_kind_time ON records(kind, occurred_at_ms);
CREATE INDEX records_time ON records(occurred_at_ms);
```

Urutan query: `occurred_at_ms DESC, id ASC`.

## Tabel `meta`

| Kunci | Nilai |
|---|---|
| `schema_version` | Versi skema, u32 big-endian. |
| `kdf_salt` | Salt tetap berversi, 32 byte. |
| `legacy_migrated_v1` | `1` setelah migrasi sukses. |
| `retention_days` | JSON objek per jenis, misalnya `{"location":7,"event":30}`. |
| `created_at_ms` | Waktu basis data dibuat. |

`PRAGMA user_version` mencerminkan `schema_version`. Versi lebih baru dari
konstanta aplikasi ditolak saat open.

## Kripto

```
data_key   = HKDF-SHA256(ikm = pairing_secret,
                        salt = "opg-storage-salt-v1",
                        info = "opg-storage-key-v1", len = 32)
export_key = Argon2id(passphrase, salt 16 byte acak, m=64 MiB, t=3, p=1)
```

- AEAD: XChaCha20-Poly1305.
- Nonce: 24 byte acak per catatan. Nonce disimpan di kolom `nonce`.
- AAD: `opg-storage-v1\0kind\0id\0device_id\0occurred_at_ms` (u64 big-endian).
- Kunci hanya di memori. Tidak ada kunci di berkas basis data.

## Muatan JSON per jenis

Muatan adalah objek JSON. Modul menyimpan yang diberikan pemanggil, tetapi
menolak kunci terlarang: `message`, `text`, `body`, `screenshot`, `image`,
`video`, `audio`, `file_content`.

| Jenis | Field wajib | Contoh |
|---|---|---|
| `event` | `type` | `{"type":"app_blocked","package":"com.game","reason":"time_limit_exceeded"}` |
| `report` | `period_start_ms`, `period_end_ms` | `{"period_start_ms":0,"period_end_ms":86400000,"summary":{"minutes":42}}` |
| `location` | `lat`, `lon` | `{"lat":-6.2,"lon":106.8,"accuracy_m":12}` |
| `domain` | `host`, `blocked` | `{"host":"example.com","blocked":true}` |
| `keyword` | `keyword`, `source` | `{"keyword":"judi","source":"typed","app":"com.x"}` |
| `enforcement_failure` | `code` | `{"code":"home_failed","package":"com.x"}` |

Validasi tambahan:

- `lat` -90 sampai 90; `lon` -180 sampai 180; `accuracy_m` 0 atau lebih.
- `source` kata kunci: `typed`, `seen`, atau `sms`.
- `code` kegagalan: `accessibility_off`, `suspend_refused`, `suspend_error`,
  `home_failed`, `rules_rejected`, atau `usage_unavailable`.
- Muatan maksimal 64 KiB setelah JSON.

## Retensi

| Jenis | Bawaan | Rentang |
|---|---|---|
| `location` | 7 hari | 1-90 |
| `report` | 30 hari | 1-90 |
| `event`, `domain`, `keyword`, `enforcement_failure` | 30 hari | 1-90 |

Peristiwa geofence adalah `event`, jadi ikut 30 hari.

`prune` menghapus `occurred_at_ms < now_ms - hari * 86_400_000`. Nilai `now_ms`
dan `occurred_at_ms` adalah u64. Perkalian memakai saturating.

## Format berkas ekspor

```
OPGEX1\n
{"version":1,"kdf":"argon2id","salt":"<base64>","m_cost":65536,"t_cost":3,"p":1,"nonce":"<base64>"}\n
<XChaCha20-Poly1305 ciphertext>
```

- AAD: baris header tanpa newline terakhir.
- Plaintext: JSONL, satu `Record` per baris, terurut `kind, occurred_at_ms, id`.
- Versi lain: `InvalidExport`.
- Impor tidak pernah menjalankan jaringan dan tidak menulis berkas sementara.

## Migrasi

| Sumber | Jenis target | Catatan |
|---|---|---|
| `rules.json` | `event` | Satu catatan model aturan. |
| `blocked-domains.json`, `time-limits.json`, `downtime.json`, `always-allowed.json`, `call-rules.json`, `capabilities.json` | `event` | Daftar aturan digabung tanpa mengubah arti. |
| `weekly-usage.json` | `report` | Data laporan lama. |
| `zones.json`, `geofence-events.json` | `event` | Riwayat lokasi menyusul di M5. |
| `comms.json` | `event` | Metadata komunikasi saja. |
| `keywords.json` | `event` | Daftar kata kunci. |
| `keyword-alerts.json` | `keyword` | Tanpa isi pesan. |

Setelah sukses, sumber diganti nama `<nama>.migrated`. Berkas yang gagal
diparse dicatat dan dibiarkan.

## Batas

- Tidak ada isi pesan, tangkapan layar, media, atau berkas pengguna.
- Tidak ada cadangan otomatis ke cloud.
- Batas ukuran basis data dan perilaku disk penuh masih pertanyaan terbuka.
