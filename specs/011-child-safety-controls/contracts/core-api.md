# Contract: Core API

Permukaan `opg-core` yang diekspos lewat UniFFI. Semua fungsi menerima `profile_id` atau `child_id` yang sudah terautentikasi. Tidak ada rahasia di parameter atau hasil.

## Filter

```text
evaluate_request(app_id: String, domain: String, profile_id: Uuid) -> FilterDecision
update_filter_list(list_id: Uuid, enabled: Boolean) -> FilterStatus
import_filter_list(name: String, category: FilterCategory, content: String) -> FilterImportReport
```

`FilterDecision` berisi `action` (`allow`, `block`, `warn`), `category` (`adult`, `ads`, `app`, `time`, `other`), dan `reason_code`. Tidak berisi URL lengkap.

Aturan:
- Domain dinormalisasi sebelum evaluasi.
- Allowlist orang tua menang atas semua aturan.
- Blokir eksplisit menang atas kategori.
- Kategori `adult` menang atas `ads`.
- Hasil harus deterministik untuk input yang sama.

## Kebijakan Aplikasi dan Waktu

```text
decide_app(package_id: String, profile_id: Uuid, now_utc: Timestamp) -> AppDecision
record_foreground(package_id: String, child_id: Uuid, seconds: Integer) -> UsageRecord
set_app_policy(profile_id: Uuid, package_id: String, action: AppAction, daily_limit_min: Integer) -> AppPolicy
```

`AppDecision` berisi `action` (`allow`, `block`, `warn`), `remaining_sec`, dan `reason_code`.

Aturan:
- Batas waktu tidak bergantung pada jam dinding.
- Pengecualian sementara memiliki `expires_at`.
- Aplikasi yang diblokir tidak boleh mendapat `allow` dari aturan kategori.

## Pairing dan Pemulihan

```text
create_pairing_code(parent_id: Uuid) -> PairingCode
complete_pairing(code: String, child_public_key: Bytes) -> PairingResult
verify_parent_credential(parent_id: Uuid, credential: String) -> Boolean
create_recovery_code(parent_id: Uuid, credential: String) -> RecoveryCodeResult
recover_parent(recovery_code: String) -> RecoveryResult
```

Aturan:
- Kode pairing berlaku maksimal 10 menit dan sekali pakai.
- Kode pemulihan ditampilkan sekali dan disimpan sebagai hash.
- Percobaan gagal dibatasi dan dicatat.
- Hasil tidak boleh memuat kredensial mentah.

## Consent dan Mode Senyap

```text
grant_consent(parent_id: Uuid, child_id: Uuid, kind: ConsentKind) -> ConsentRecord
revoke_consent(consent_id: Uuid) -> ConsentRecord
can_use_silent_mode(profile_id: Uuid) -> Boolean
```

Aturan:
- `can_use_silent_mode` hanya `true` bila consent `silent_mode` aktif.
- Mode senyap tidak mengubah indikator sistem operasi.

## Laporan dan Data

```text
list_usage(child_id: Uuid, from_utc: Timestamp, to_utc: Timestamp) -> List<UsageRecord>
list_blocked(child_id: Uuid, from_utc: Timestamp, to_utc: Timestamp) -> List<BlockedEvent>
export_data(child_id: Uuid) -> ExportResult
delete_data(child_id: Uuid) -> DeleteResult
append_audit(actor: Actor, action: String, target: String) -> AuditRecord
```

Aturan:
- Ekspor tidak memuat URL lengkap atau isi pesan mentah.
- Hapus data harus atomik dan dapat diverifikasi.
- Audit log tidak dapat diubah atau dihapus oleh agen anak.

## Remote Session

```text
request_remote_session(child_id: Uuid, parent_id: Uuid, kind: RemoteKind, consent_id: Uuid?, camera_facing: CameraFacing?) -> RemoteSession
start_remote_session(session_id: Uuid, credential: String) -> RemoteSession
end_remote_session(session_id: Uuid, reason: String) -> RemoteSession
list_remote_sessions(child_id: Uuid) -> List<RemoteSession>
```

Aturan:
- Maksimal satu sesi aktif per perangkat anak.
- Durasi maksimal 15 menit.
- `consent_id` wajib untuk mode senyap.
- `camera_facing` wajib bila `kind` adalah `camera`; nilai `front` atau `back`.
- Setiap transisi dicatat.

## Penggunaan Data, Lokasi Real-Time, dan Riwayat Perjalanan

```text
record_data_usage(child_id: Uuid, package_id: String, network_type: NetworkType, rx_bytes: Integer, tx_bytes: Integer, period_start: Timestamp, period_end: Timestamp) -> DataUsageRecord
list_data_usage(child_id: Uuid, from_utc: Timestamp, to_utc: Timestamp) -> List<DataUsageRecord>
latest_location(child_id: Uuid) -> LocationSnapshot?
list_location_history(child_id: Uuid, from_utc: Timestamp, to_utc: Timestamp) -> List<LocationHistory>
delete_location_history(child_id: Uuid) -> DeleteResult
```

Aturan:
- `network_type` adalah `mobile` atau `wifi`. `rx_bytes` dan `tx_bytes` tidak negatif.
- Laporan data usage harus berbeda maksimal 5% dari penghitung OS.
- Lokasi real-time berasal dari `LocationSnapshot` terbaru dengan latensi maksimal 60 detik. Indikator sistem operasi tetap terlihat.
- Riwayat perjalanan disimpan maksimal 30 hari dan dapat dihapus per anak.

## Kata Kunci dan Bukti Obrolan AI

```text
upsert_keyword_rule(profile_id: Uuid, keyword: String, category: String, target_apps: List<String>) -> KeywordRule
list_keyword_rules(profile_id: Uuid) -> List<KeywordRule>
record_keyword_match(child_id: Uuid, rule_id: Uuid, package_id: String, kind: KeywordKind) -> KeywordMatch
capture_chat_evidence(child_id: Uuid, match_id: Uuid, consent_id: Uuid, encrypted_blob: Bytes) -> ChatEvidence
list_chat_evidence(child_id: Uuid) -> List<ChatEvidence>
delete_chat_evidence(evidence_id: Uuid) -> DeleteResult
```

Aturan:
- Daftar kata kunci dikelola lokal dan tidak dikirim keluar perangkat.
- `KeywordMatch` tidak memuat isi pesan.
- `capture_chat_evidence` hanya menerima `match_id` dari kecocokan pada aplikasi obrolan AI.
- `capture_chat_evidence` wajib consent `chat_evidence` yang aktif.
- `encrypted_blob` sudah terenkripsi sebelum masuk inti. Bukti dihapus setelah 30 hari.

## Blokir Panggilan dan SMS

```text
upsert_call_block_rule(profile_id: Uuid, list_type: CallListType, number: String, is_spam: Boolean) -> CallBlockRule
list_call_block_rules(profile_id: Uuid) -> List<CallBlockRule>
decide_call(profile_id: Uuid, number: String) -> CallDecision
decide_sms(profile_id: Uuid, number: String) -> CallDecision
record_call_block_attempt(child_id: Uuid, number: String, channel: BlockChannel) -> BlockedEvent
```

Aturan:
- `decide_call` dan `decide_sms` selalu mengembalikan `allow` untuk nomor darurat.
- Allowlist menang atas blocklist.
- Setiap upaya blokir tercatat di audit log dan terlihat oleh anak serta orang tua.
- Bila peran sistem tidak tersedia, status dikembalikan sebagai `best_effort`.

## Error

`CoreError` mencakup `InvalidInput`, `Unauthorized`, `ConsentRequired`, `PolicyBlocked`, `StorageFull`, `NotFound`, dan `Conflict`. Pesan error tidak boleh memuat data sensitif.
