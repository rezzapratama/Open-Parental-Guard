# Data Model: Kontrol Keamanan Anak

Semua ID memakai UUID v4. Semua waktu memakai ISO 8601 UTC. Data disimpan di storage lokal terenkripsi. Retensi bawaan 30 hari.

## Entitas

### ParentDevice

| Field | Type | Notes |
|---|---|---|
| id | UUID | Primary key |
| display_name | String | 1-64 karakter |
| public_key | Bytes | Kunci publik perangkat |
| created_at | Timestamp | |
| last_seen_at | Timestamp | |

Relasi: satu `ParentDevice` memiliki banyak `Pairing` dan `RecoveryCode`.

### ChildDevice

| Field | Type | Notes |
|---|---|---|
| id | UUID | Primary key |
| display_name | String | 1-64 karakter |
| platform | Enum | `android` untuk v1 |
| public_key | Bytes | Kunci publik perangkat |
| protection_state | Enum | `protected`, `offline`, `tampered`, `unpaired` |
| last_sync_at | Timestamp | |
| battery_pct | Integer | 0-100 |
| connectivity | String | Ringkasan koneksi |

Transisi: `unpaired` → `protected`; `protected` ↔ `offline`; `protected` → `tampered`; semua → `unpaired` setelah unpair.

### Pairing

| Field | Type | Notes |
|---|---|---|
| id | UUID | Primary key |
| parent_id | UUID | FK ParentDevice |
| child_id | UUID | FK ChildDevice |
| state | Enum | `pending`, `active`, `revoked` |
| created_at | Timestamp | |
| expires_at | Timestamp | Maksimal 10 menit setelah dibuat |

Aturan: maksimal satu pairing `active` per pasangan perangkat.

### ProtectionProfile

| Field | Type | Notes |
|---|---|---|
| id | UUID | Primary key |
| child_id | UUID | FK ChildDevice |
| name | String | 1-64 karakter |
| mode | Enum | `normal`, `silent` |
| consent_id | UUID? | Wajib saat `silent` |
| created_at | Timestamp | |
| updated_at | Timestamp | |

### PolicyRule

| Field | Type | Notes |
|---|---|---|
| id | UUID | Primary key |
| profile_id | UUID | FK ProtectionProfile |
| type | Enum | `category`, `domain`, `app`, `schedule`, `time_limit`, `geofence` |
| target | String | Domain, package, atau kategori |
| action | Enum | `allow`, `block`, `warn` |
| priority | Integer | 0-100. Nilai lebih tinggi menang |
| enabled | Boolean | |
| updated_at | Timestamp | |

Urutan evaluasi: allowlist eksplisit, blokir eksplisit, kategori, default.

### FilterList

| Field | Type | Notes |
|---|---|---|
| id | UUID | Primary key |
| name | String | 1-64 karakter |
| category | Enum | `adult`, `ads`, `tracker` |
| source | String | Asal yang diimpor pengguna |
| version | String | |
| checksum | String | SHA-256 |
| enabled | Boolean | |
| updated_at | Timestamp | |

Aturan: daftar pihak ketiga tidak dibundel di repo. Pembaruan atomik. Daftar lama tetap dipakai saat gagal.

### AppPolicy

| Field | Type | Notes |
|---|---|---|
| id | UUID | Primary key |
| profile_id | UUID | FK ProtectionProfile |
| package_id | String | Format package Android |
| action | Enum | `allow`, `block`, `limit` |
| daily_limit_min | Integer | 0-1440 |
| schedule_json | JSON | Daftar jadwal |
| updated_at | Timestamp | |

### UsageRecord

| Field | Type | Notes |
|---|---|---|
| id | UUID | Primary key |
| child_id | UUID | FK ChildDevice |
| package_id | String | |
| date | Date | Zona waktu perangkat |
| foreground_sec | Integer | 0-86400 |
| unlocks | Integer | |
| last_used_at | Timestamp | |

### BlockedEvent

| Field | Type | Notes |
|---|---|---|
| id | UUID | Primary key |
| child_id | UUID | FK ChildDevice |
| package_id | String | |
| category | Enum | `adult`, `ads`, `app`, `time`, `other` |
| action_taken | Enum | `blocked`, `warned` |
| occurred_at | Timestamp | |

Aturan: tidak menyimpan URL lengkap.

### Alert

| Field | Type | Notes |
|---|---|---|
| id | UUID | Primary key |
| child_id | UUID | FK ChildDevice |
| type | Enum | `bypass`, `tamper`, `geofence`, `sos`, `low_battery` |
| severity | Enum | `info`, `warning`, `critical` |
| payload_json | JSON | Harus disanitasi. Tanpa rahasia |
| created_at | Timestamp | |
| read_at | Timestamp? | |

### LocationSnapshot

| Field | Type | Notes |
|---|---|---|
| id | UUID | Primary key |
| child_id | UUID | FK ChildDevice |
| latitude | Float | -90..90 |
| longitude | Float | -180..180 |
| accuracy_m | Float | >= 0 |
| permission_state | Enum | `granted`, `denied`, `background_denied` |
| captured_at | Timestamp | |

### Geofence

| Field | Type | Notes |
|---|---|---|
| id | UUID | Primary key |
| profile_id | UUID | FK ProtectionProfile |
| name | String | 1-64 karakter |
| center_lat | Float | -90..90 |
| center_lon | Float | -180..180 |
| radius_m | Integer | 50-5000 |
| enter_alert | Boolean | |
| exit_alert | Boolean | |
| enabled | Boolean | |

### SOSEvent

| Field | Type | Notes |
|---|---|---|
| id | UUID | Primary key |
| child_id | UUID | FK ChildDevice |
| location_id | UUID? | FK LocationSnapshot |
| delivery_state | Enum | `pending`, `sent`, `fallback`, `failed` |
| created_at | Timestamp | |
| delivered_at | Timestamp? | |

Transisi: `pending` → `sent` atau `fallback`; `pending` → `failed` setelah batas waktu.

### NotificationRecord

| Field | Type | Notes |
|---|---|---|
| id | UUID | Primary key |
| child_id | UUID | FK ChildDevice |
| package_id | String | |
| category | String | Kategori aplikasi |
| title_redacted | String | Redaksi bawaan |
| body_redacted | String | Redaksi bawaan |
| posted_at | Timestamp | |

### CommunicationRecord

| Field | Type | Notes |
|---|---|---|
| id | UUID | Primary key |
| child_id | UUID | FK ChildDevice |
| type | Enum | `call`, `sms` |
| counterparty | String | Terenkripsi di storage |
| direction | Enum | `incoming`, `outgoing`, `missed` |
| occurred_at | Timestamp | |
| duration_sec | Integer? | Untuk panggilan |
| content_opt_in | Boolean | Bawaan `false` |
| content_ref | String? | Referensi terenkripsi. Bukan isi mentah |

### RemoteSession

| Field | Type | Notes |
|---|---|---|
| id | UUID | Primary key |
| child_id | UUID | FK ChildDevice |
| parent_id | UUID | FK ParentDevice |
| type | Enum | `camera`, `microphone`, `screen` |
| camera_facing | Enum? | `front`, `back`. Wajib untuk `camera` |
| state | Enum | `requested`, `active`, `ended`, `failed` |
| consent_id | UUID? | Wajib untuk mode senyap |
| started_at | Timestamp? | |
| ended_at | Timestamp? | |
| termination_reason | String? | |
| bytes_sent | Integer | |

Aturan: durasi maksimal 15 menit. Transisi: `requested` → `active` → `ended`; `requested`/`active` → `failed`.

### ConsentRecord

| Field | Type | Notes |
|---|---|---|
| id | UUID | Primary key |
| parent_id | UUID | FK ParentDevice |
| child_id | UUID | FK ChildDevice |
| kind | Enum | `silent_mode`, `message_content`, `remote_access`, `chat_evidence` |
| granted_at | Timestamp | |
| revoked_at | Timestamp? | |
| evidence | String | Ringkasan persetujuan, tanpa rahasia |

### RecoveryCode

| Field | Type | Notes |
|---|---|---|
| id | UUID | Primary key |
| parent_id | UUID | FK ParentDevice |
| code_hash | String | Hash Argon2id. Kode mentah tidak disimpan |
| created_at | Timestamp | |
| used_at | Timestamp? | |

### DataUsageRecord

| Field | Type | Notes |
|---|---|---|
| id | UUID | Primary key |
| child_id | UUID | FK ChildDevice |
| package_id | String | |
| network_type | Enum | `mobile`, `wifi` |
| period_start | Timestamp | Awal periode laporan |
| period_end | Timestamp | Akhir periode laporan |
| rx_bytes | Integer | >= 0 |
| tx_bytes | Integer | >= 0 |
| recorded_at | Timestamp | |

Aturan: selisih terhadap penghitung OS maksimal 5%. Tidak menyimpan URL atau isi.

### LocationHistory

| Field | Type | Notes |
|---|---|---|
| id | UUID | Primary key |
| child_id | UUID | FK ChildDevice |
| latitude | Float | -90..90 |
| longitude | Float | -180..180 |
| accuracy_m | Float | >= 0 |
| recorded_at | Timestamp | |
| trip_id | UUID? | Pengelompokan perjalanan |

Aturan: retensi 30 hari. Dapat dihapus per anak.

### KeywordRule

| Field | Type | Notes |
|---|---|---|
| id | UUID | Primary key |
| profile_id | UUID | FK ProtectionProfile |
| keyword | String | 1-64 karakter, terenkripsi di storage |
| category | String | Kategori lokal |
| target_apps_json | JSON | Daftar paket sasaran |
| enabled | Boolean | |
| updated_at | Timestamp | |

Aturan: dikelola lokal. Tidak dikirim keluar perangkat.

### KeywordMatch

| Field | Type | Notes |
|---|---|---|
| id | UUID | Primary key |
| child_id | UUID | FK ChildDevice |
| rule_id | UUID | FK KeywordRule |
| package_id | String | |
| kind | Enum | `social`, `chat`, `ai_chat`, `sms` |
| occurred_at | Timestamp | |
| evidence_id | UUID? | FK ChatEvidence |

Aturan: tanpa isi pesan. Hanya event kecocokan yang disimpan.

### ChatEvidence

| Field | Type | Notes |
|---|---|---|
| id | UUID | Primary key |
| child_id | UUID | FK ChildDevice |
| match_id | UUID | FK KeywordMatch |
| consent_id | UUID | FK ConsentRecord |
| encrypted_blob | Bytes | Tangkapan layar terenkripsi |
| captured_at | Timestamp | |
| expires_at | Timestamp | Maksimal 30 hari setelah `captured_at` |

Aturan: hanya dibuat dari kecocokan kata kunci pada aplikasi obrolan AI. Wajib consent `chat_evidence`. Dihapus setelah 30 hari.

### CallBlockRule

| Field | Type | Notes |
|---|---|---|
| id | UUID | Primary key |
| profile_id | UUID | FK ProtectionProfile |
| list_type | Enum | `allow`, `block` |
| number | String | Terenkripsi di storage |
| is_spam | Boolean | Bawaan `false` |
| enabled | Boolean | |
| updated_at | Timestamp | |

Aturan: nomor darurat selalu dikecualikan. Upaya blokir dicatat di audit log dan terlihat oleh anak serta orang tua.

## Aturan Validasi Lintas Entitas

- Semua record milik `child_id` harus dapat dihapus dalam satu transaksi saat unpair.
- Retensi 30 hari menghapus `UsageRecord`, `BlockedEvent`, `NotificationRecord`, `CommunicationRecord`, `RemoteSession`, `DataUsageRecord`, `LocationHistory`, `KeywordMatch`, dan `ChatEvidence` yang lebih tua.
- `ChatEvidence` wajib merujuk consent `chat_evidence` yang aktif saat penangkapan. Hapus consent menghapus bukti terkait.
- `CallBlockRule` tidak boleh memblokir nomor darurat. Upaya blokir masuk audit log dan terlihat oleh anak serta orang tua.
- `KeywordRule` dan isi pesan tidak pernah dikirim keluar perangkat. `KeywordMatch` tidak memuat isi pesan.
- `LocationHistory` dapat dihapus per anak kapan saja dari dashboard.
- `Alert` dan `SOSEvent` disimpan sampai orang tua menandainya selesai, maksimal 90 hari.
- Audit log bersifat append-only. Entri tidak dapat diubah.
- Timestamp tidak boleh lebih dari 5 menit di masa depan, kecuali jadwal.
- Tidak ada URL lengkap, isi pesan mentah, kredensial, atau path lokal sensitif di record laporan.
