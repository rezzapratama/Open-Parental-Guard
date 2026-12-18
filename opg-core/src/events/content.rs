//! Permintaan isi pesan sekali pakai.
//!
//! Orang tua meminta satu pesan setelah membuka dashboard. Anak hanya membaca
//! pesan itu bila permintaan belum kedaluwarsa dan consent aktif. Hasil dibatasi
//! ukurannya, tidak pernah disimpan di anak, dan ringkasan audit tidak memuat
//! isi pesan.

use serde::{Deserialize, Serialize};

use crate::session::{ConsentKind, ConsentRecord};

use super::EventsError;

/// Umur satu permintaan: 5 menit.
pub const CONTENT_REQUEST_TTL_MS: u64 = 5 * 60_000;
/// Batas isi pesan yang dikirim balik.
pub const MAX_CONTENT_CHARS: usize = 4_096;
/// Batas panjang id permintaan dan id record.
pub const MAX_CONTENT_ID_LEN: usize = 200;

/// Jenis sumber isi pesan.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ContentKind {
    Sms,
    Notification,
}

impl ContentKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ContentKind::Sms => "sms",
            ContentKind::Notification => "notification",
        }
    }
}

/// Permintaan satu isi pesan untuk satu record.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct ContentRequest {
    pub id: String,
    /// Token perangkat tujuan. Perangkat lain tidak menerima permintaan ini.
    #[serde(default)]
    pub device: String,
    pub kind: ContentKind,
    pub record_id: String,
    pub requested_at_ms: u64,
    pub expires_at_ms: u64,
}

impl ContentRequest {
    /// Membuat permintaan yang berakhir 5 menit setelah `now_ms`.
    pub fn new(
        id: &str,
        device: &str,
        kind: ContentKind,
        record_id: &str,
        now_ms: u64,
    ) -> Result<Self, EventsError> {
        if !valid_id(id) || !valid_id(device) || !valid_id(record_id) {
            return Err(EventsError::InvalidRequest);
        }
        Ok(Self {
            id: id.to_string(),
            device: device.to_string(),
            kind,
            record_id: record_id.to_string(),
            requested_at_ms: now_ms,
            expires_at_ms: now_ms.saturating_add(CONTENT_REQUEST_TTL_MS),
        })
    }

    /// True bila permintaan belum kedaluwarsa pada `now_ms`.
    pub fn is_active(&self, now_ms: u64) -> bool {
        now_ms >= self.requested_at_ms && now_ms < self.expires_at_ms
    }

    pub fn validate(&self) -> Result<(), EventsError> {
        if !valid_id(&self.id) || !valid_id(&self.device) || !valid_id(&self.record_id) {
            return Err(EventsError::InvalidRequest);
        }
        if self.expires_at_ms <= self.requested_at_ms
            || self.expires_at_ms - self.requested_at_ms > CONTENT_REQUEST_TTL_MS
        {
            return Err(EventsError::InvalidRequest);
        }
        Ok(())
    }
}

/// True hanya bila kredensial orang tua sah, consent aktif, dan permintaan aktif.
pub fn content_allowed(
    credential_ok: bool,
    consent: Option<&ConsentRecord>,
    request: &ContentRequest,
    now_ms: u64,
) -> bool {
    credential_ok
        && request.validate().is_ok()
        && request.is_active(now_ms)
        && matches!(consent, Some(c) if c.kind == ConsentKind::MessageContent && c.is_active(now_ms))
}

/// Hasil satu permintaan. `text` hanya hidup di memori dashboard.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct ContentResult {
    pub id: String,
    pub ok: bool,
    pub text: String,
    pub truncated: bool,
}

impl ContentResult {
    /// Membungkus isi pesan, memotongnya ke batas karakter.
    pub fn new(id: &str, text: &str) -> Result<Self, EventsError> {
        if !valid_id(id) {
            return Err(EventsError::InvalidRequest);
        }
        let truncated = text.chars().count() > MAX_CONTENT_CHARS;
        let text: String = text.chars().take(MAX_CONTENT_CHARS).collect();
        Ok(Self {
            id: id.to_string(),
            ok: true,
            text,
            truncated,
        })
    }

    /// Hasil penolakan tanpa isi.
    pub fn refused(id: &str) -> Result<Self, EventsError> {
        if !valid_id(id) {
            return Err(EventsError::InvalidRequest);
        }
        Ok(Self {
            id: id.to_string(),
            ok: false,
            text: String::new(),
            truncated: false,
        })
    }

    /// Ringkasan untuk audit log: id dan hasil saja, tanpa isi pesan.
    pub fn audit_summary(&self) -> String {
        format!("{} ok={} truncated={}", self.id, self.ok, self.truncated)
    }
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_CONTENT_ID_LEN
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == ':' || c == '.')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn consent(kind: ConsentKind, granted: u64, revoked: Option<u64>) -> ConsentRecord {
        ConsentRecord {
            kind,
            granted_at_ms: granted,
            revoked_at_ms: revoked,
        }
    }

    #[test]
    fn request_expires_after_ttl() {
        let r = ContentRequest::new("req_1", "dev_1", ContentKind::Sms, "sms:1", 1_000).unwrap();
        assert!(!r.is_active(999));
        assert!(r.is_active(1_000));
        assert!(r.is_active(1_000 + CONTENT_REQUEST_TTL_MS - 1));
        assert!(!r.is_active(1_000 + CONTENT_REQUEST_TTL_MS));
    }

    #[test]
    fn reveal_needs_credential_consent_and_active_request() {
        let r = ContentRequest::new("req_1", "dev_1", ContentKind::Sms, "sms:1", 1_000).unwrap();
        let c = consent(ConsentKind::MessageContent, 0, None);
        assert!(!content_allowed(false, Some(&c), &r, 2_000));
        assert!(!content_allowed(true, None, &r, 2_000));
        assert!(!content_allowed(
            true,
            Some(&c),
            &r,
            1_000 + CONTENT_REQUEST_TTL_MS
        ));
        assert!(content_allowed(true, Some(&c), &r, 2_000));
        let revoked = consent(ConsentKind::MessageContent, 0, Some(1_500));
        assert!(!content_allowed(true, Some(&revoked), &r, 2_000));
    }

    #[test]
    fn result_is_capped_and_audit_has_no_body() {
        let body = "rahasia ".repeat(MAX_CONTENT_CHARS);
        let result = ContentResult::new("req_1", &body).unwrap();
        assert!(result.truncated);
        assert_eq!(result.text.chars().count(), MAX_CONTENT_CHARS);
        let audit = result.audit_summary();
        assert!(audit.contains("req_1"));
        assert!(!audit.contains("rahasia"));
    }

    #[test]
    fn request_needs_a_device() {
        assert_eq!(
            ContentRequest::new("req_1", "", ContentKind::Sms, "sms:1", 0),
            Err(EventsError::InvalidRequest)
        );
    }

    #[test]
    fn invalid_ids_and_windows_are_refused() {
        assert_eq!(
            ContentRequest::new("a/b", "dev_1", ContentKind::Sms, "sms:1", 0),
            Err(EventsError::InvalidRequest)
        );
        assert_eq!(
            ContentRequest::new("req_1", "dev_1", ContentKind::Sms, "", 0),
            Err(EventsError::InvalidRequest)
        );
        let mut r = ContentRequest::new("req_1", "dev_1", ContentKind::Sms, "sms:1", 0).unwrap();
        r.expires_at_ms = CONTENT_REQUEST_TTL_MS + 1;
        assert_eq!(r.validate(), Err(EventsError::InvalidRequest));
    }

    #[test]
    fn refused_result_has_no_text() {
        let r = ContentResult::refused("req_1").unwrap();
        assert!(!r.ok);
        assert!(r.text.is_empty());
        assert_eq!(r.audit_summary(), "req_1 ok=false truncated=false");
    }
}
