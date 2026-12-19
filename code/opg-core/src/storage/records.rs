//! Typed records written to and read from the database.

use serde::{Deserialize, Serialize};

/// The kinds of data the store keeps. Never message text or media.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "snake_case")]
pub enum RecordKind {
    Event,
    Report,
    Location,
    Domain,
    Keyword,
    EnforcementFailure,
    ParentDevice,
    ChildDevice,
    Pairing,
    ProtectionProfile,
    PolicyRule,
    FilterList,
    AppPolicy,
    UsageRecord,
    BlockedEvent,
    Alert,
    LocationSnapshot,
    Geofence,
    SosEvent,
    NotificationRecord,
    CommunicationRecord,
    RemoteSession,
    ConsentRecord,
    RecoveryCode,
    DataUsageRecord,
    LocationHistory,
    KeywordRule,
    KeywordMatch,
    ChatEvidence,
    CallBlockRule,
}

impl RecordKind {
    pub const ALL: [RecordKind; 30] = [
        RecordKind::Event,
        RecordKind::Report,
        RecordKind::Location,
        RecordKind::Domain,
        RecordKind::Keyword,
        RecordKind::EnforcementFailure,
        RecordKind::ParentDevice,
        RecordKind::ChildDevice,
        RecordKind::Pairing,
        RecordKind::ProtectionProfile,
        RecordKind::PolicyRule,
        RecordKind::FilterList,
        RecordKind::AppPolicy,
        RecordKind::UsageRecord,
        RecordKind::BlockedEvent,
        RecordKind::Alert,
        RecordKind::LocationSnapshot,
        RecordKind::Geofence,
        RecordKind::SosEvent,
        RecordKind::NotificationRecord,
        RecordKind::CommunicationRecord,
        RecordKind::RemoteSession,
        RecordKind::ConsentRecord,
        RecordKind::RecoveryCode,
        RecordKind::DataUsageRecord,
        RecordKind::LocationHistory,
        RecordKind::KeywordRule,
        RecordKind::KeywordMatch,
        RecordKind::ChatEvidence,
        RecordKind::CallBlockRule,
    ];

    /// The name stored on disk.
    pub fn as_str(self) -> &'static str {
        match self {
            RecordKind::Event => "event",
            RecordKind::Report => "report",
            RecordKind::Location => "location",
            RecordKind::Domain => "domain",
            RecordKind::Keyword => "keyword",
            RecordKind::EnforcementFailure => "enforcement_failure",
            RecordKind::ParentDevice => "parent_device",
            RecordKind::ChildDevice => "child_device",
            RecordKind::Pairing => "pairing",
            RecordKind::ProtectionProfile => "protection_profile",
            RecordKind::PolicyRule => "policy_rule",
            RecordKind::FilterList => "filter_list",
            RecordKind::AppPolicy => "app_policy",
            RecordKind::UsageRecord => "usage_record",
            RecordKind::BlockedEvent => "blocked_event",
            RecordKind::Alert => "alert",
            RecordKind::LocationSnapshot => "location_snapshot",
            RecordKind::Geofence => "geofence",
            RecordKind::SosEvent => "sos_event",
            RecordKind::NotificationRecord => "notification_record",
            RecordKind::CommunicationRecord => "communication_record",
            RecordKind::RemoteSession => "remote_session",
            RecordKind::ConsentRecord => "consent_record",
            RecordKind::RecoveryCode => "recovery_code",
            RecordKind::DataUsageRecord => "data_usage_record",
            RecordKind::LocationHistory => "location_history",
            RecordKind::KeywordRule => "keyword_rule",
            RecordKind::KeywordMatch => "keyword_match",
            RecordKind::ChatEvidence => "chat_evidence",
            RecordKind::CallBlockRule => "call_block_rule",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == s)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct RecordInput {
    pub id: String,
    pub kind: RecordKind,
    pub device_id: String,
    pub occurred_at_ms: u64,
    pub payload_json: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct Record {
    pub id: String,
    pub kind: RecordKind,
    pub device_id: String,
    pub occurred_at_ms: u64,
    pub payload_json: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ReportCount {
    pub kind: RecordKind,
    pub count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct Report {
    pub from_ms: u64,
    pub to_ms: u64,
    pub generated_at_ms: u64,
    pub counts: Vec<ReportCount>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ImportReport {
    pub inserted: u64,
    pub skipped: u64,
    pub conflicts: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct MigrationReport {
    pub migrated: u64,
    pub skipped: u64,
    pub files: Vec<String>,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error, uniffi::Error)]
pub enum StorageError {
    #[error("path penyimpanan tidak valid")]
    InvalidPath,
    #[error("basis data tidak dapat dibuka")]
    OpenFailed,
    #[error("skema data lebih baru dari aplikasi")]
    SchemaTooNew,
    #[error("kunci salah atau data rusak")]
    KeyInvalid,
    #[error("catatan tidak valid")]
    InvalidRecord,
    #[error("berkas ekspor tidak valid")]
    InvalidExport,
    #[error("operasi penyimpanan gagal")]
    Io,
}

/// Keys a payload may never carry: message text and media belong outside the store.
const FORBIDDEN_KEYS: [&str; 8] = [
    "message",
    "text",
    "body",
    "screenshot",
    "image",
    "video",
    "audio",
    "file_content",
];

/// The furthest a record may sit in the future, for clock skew.
pub const MAX_FUTURE_MS: u64 = 24 * 60 * 60 * 1000;

impl RecordInput {
    pub const MAX_PAYLOAD_BYTES: usize = 64 * 1024;

    /// Checks the fields this module owns. Per-kind payload fields come later.
    pub fn validate(&self, now_ms: u64) -> Result<(), StorageError> {
        let id_len = self.id.chars().count();
        if id_len == 0 || id_len > 128 {
            return Err(StorageError::InvalidRecord);
        }
        let device_len = self.device_id.chars().count();
        if device_len == 0 || device_len > 128 {
            return Err(StorageError::InvalidRecord);
        }
        if self.payload_json.len() > Self::MAX_PAYLOAD_BYTES {
            return Err(StorageError::InvalidRecord);
        }
        if self.occurred_at_ms.saturating_sub(now_ms) > MAX_FUTURE_MS {
            return Err(StorageError::InvalidRecord);
        }
        let value: serde_json::Value =
            serde_json::from_str(&self.payload_json).map_err(|_| StorageError::InvalidRecord)?;
        if !value.is_object() || has_forbidden_key(&value) {
            return Err(StorageError::InvalidRecord);
        }
        Ok(())
    }
}

impl Record {
    pub fn as_input(&self) -> RecordInput {
        RecordInput {
            id: self.id.clone(),
            kind: self.kind,
            device_id: self.device_id.clone(),
            occurred_at_ms: self.occurred_at_ms,
            payload_json: self.payload_json.clone(),
        }
    }
}

fn has_forbidden_key(value: &serde_json::Value) -> bool {
    match value {
        serde_json::Value::Object(map) => map
            .iter()
            .any(|(key, value)| FORBIDDEN_KEYS.contains(&key.as_str()) || has_forbidden_key(value)),
        serde_json::Value::Array(items) => items.iter().any(has_forbidden_key),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_000_000;

    fn input(id: &str, payload: &str) -> RecordInput {
        RecordInput {
            id: id.into(),
            kind: RecordKind::Event,
            device_id: "dev".into(),
            occurred_at_ms: NOW,
            payload_json: payload.into(),
        }
    }

    #[test]
    fn a_plain_object_passes() {
        input("a", r#"{"type":"app_blocked"}"#)
            .validate(NOW)
            .unwrap();
    }

    #[test]
    fn empty_or_oversized_ids_fail() {
        assert_eq!(
            input("", "{}").validate(NOW),
            Err(StorageError::InvalidRecord)
        );
        let long = "x".repeat(129);
        assert_eq!(
            input(&long, "{}").validate(NOW),
            Err(StorageError::InvalidRecord)
        );
    }

    #[test]
    fn a_payload_over_64_kib_fails() {
        let big = format!(
            r#"{{"pad":"{}"}}"#,
            "x".repeat(RecordInput::MAX_PAYLOAD_BYTES)
        );
        assert_eq!(
            input("a", &big).validate(NOW),
            Err(StorageError::InvalidRecord)
        );
    }

    #[test]
    fn forbidden_keys_fail_even_nested() {
        for payload in [
            r#"{"message":"hi"}"#,
            r#"{"summary":{"text":"hi"}}"#,
            r#"{"items":[{"image":"x"}]}"#,
        ] {
            assert_eq!(
                input("a", payload).validate(NOW),
                Err(StorageError::InvalidRecord)
            );
        }
    }

    #[test]
    fn a_non_object_or_broken_payload_fails() {
        for payload in ["[]", "null", "not json"] {
            assert_eq!(
                input("a", payload).validate(NOW),
                Err(StorageError::InvalidRecord)
            );
        }
    }

    #[test]
    fn more_than_a_day_ahead_fails() {
        let mut record = input("a", "{}");
        record.occurred_at_ms = NOW + MAX_FUTURE_MS + 1;
        assert_eq!(record.validate(NOW), Err(StorageError::InvalidRecord));
        record.occurred_at_ms = NOW + MAX_FUTURE_MS;
        record.validate(NOW).unwrap();
    }

    #[test]
    fn kinds_round_trip_through_their_disk_names() {
        for kind in RecordKind::ALL {
            assert_eq!(RecordKind::parse(kind.as_str()), Some(kind));
        }
        assert_eq!(RecordKind::parse("unknown"), None);
    }

    #[test]
    fn every_kind_has_a_unique_disk_name() {
        let mut names: Vec<&str> = RecordKind::ALL.iter().map(|kind| kind.as_str()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), RecordKind::ALL.len());
    }
}
