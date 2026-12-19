//! Catatan upaya blokir panggilan atau SMS.
//!
//! Hanya metadata: jenis, nomor, waktu, dan tindakan. Tidak ada isi pesan.

use serde::{Deserialize, Serialize};

use super::EventsError;

/// Batas panjang nomor dan id.
pub const MAX_ATTEMPT_NUMBER_LEN: usize = 64;

/// Satu upaya blokir dari perangkat anak.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct BlockedAttempt {
    /// `call` atau `sms`.
    pub kind: String,
    pub number: String,
    pub time_ms: u64,
    /// `blocked` bila ditolak, `cannot_block` bila platform tidak mengizinkan.
    pub action: String,
}

impl BlockedAttempt {
    pub fn new(kind: &str, number: &str, time_ms: u64, action: &str) -> Result<Self, EventsError> {
        let attempt = Self {
            kind: kind.to_string(),
            number: number.trim().to_string(),
            time_ms,
            action: action.to_string(),
        };
        attempt.validate()?;
        Ok(attempt)
    }

    pub fn validate(&self) -> Result<(), EventsError> {
        if self.kind != "call" && self.kind != "sms" {
            return Err(EventsError::InvalidBlockedAttempt);
        }
        if self.action != "blocked" && self.action != "cannot_block" {
            return Err(EventsError::InvalidBlockedAttempt);
        }
        if self.number.is_empty()
            || self.number.len() > MAX_ATTEMPT_NUMBER_LEN
            || self.number.chars().any(|c| c.is_control())
            || (self.number != "unknown" && !self.number.chars().any(|c| c.is_ascii_digit()))
        {
            return Err(EventsError::InvalidBlockedAttempt);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_attempt_has_no_content_keys() {
        let attempt = BlockedAttempt::new("call", "+6281", 5, "blocked").unwrap();
        let value = serde_json::to_value(&attempt).unwrap();
        let mut keys: Vec<&str> = value
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(keys, vec!["action", "kind", "number", "time_ms"]);
        for forbidden in ["text", "body", "message", "content"] {
            assert!(!value.as_object().unwrap().contains_key(forbidden));
        }
    }

    #[test]
    fn invalid_kind_action_or_number_is_refused() {
        assert_eq!(
            BlockedAttempt::new("email", "+6281", 5, "blocked"),
            Err(EventsError::InvalidBlockedAttempt)
        );
        assert_eq!(
            BlockedAttempt::new("call", "+6281", 5, "maybe"),
            Err(EventsError::InvalidBlockedAttempt)
        );
        assert_eq!(
            BlockedAttempt::new("call", "abc", 5, "blocked"),
            Err(EventsError::InvalidBlockedAttempt)
        );
        assert_eq!(
            BlockedAttempt::new("call", "+62\n81", 5, "blocked"),
            Err(EventsError::InvalidBlockedAttempt)
        );
    }
}
