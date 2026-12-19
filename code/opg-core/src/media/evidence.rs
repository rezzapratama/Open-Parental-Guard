//! Kebijakan bukti tangkapan layar obrolan AI.
//!
//! Tangkapan hanya boleh dibuat saat kata kunci cocok DAN consent bukti
//! obrolan aktif. Metadata di sini tidak pernah memuat isi pesan. Bukti
//! disimpan pemanggil (storage terenkripsi) dan dihapus setelah 30 hari.

use crate::session::{ConsentKind, ConsentRecord};
use serde::{Deserialize, Serialize};

use super::{MediaError, MAX_ID_LEN};

/// Retensi bukti obrolan: 30 hari.
pub const CHAT_EVIDENCE_RETENTION_MS: u64 = 30 * 24 * 60 * 60 * 1000;
/// Batas ukuran satu bukti.
pub const MAX_CHAT_EVIDENCE_BYTES: u64 = 2 * 1024 * 1024;
/// Format gambar yang diterima.
pub const CHAT_EVIDENCE_MIMES: &[&str] = &["image/jpeg", "image/png"];
/// Batas panjang nama aplikasi dan kata kunci.
pub const MAX_CHAT_LABEL_CHARS: usize = 128;

/// Metadata satu bukti tangkapan layar. Tanpa isi pesan atau gambar.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct ChatEvidenceMeta {
    pub id: String,
    pub app: String,
    pub keyword: String,
    pub captured_at_ms: u64,
    pub mime: String,
    pub bytes: u64,
}

impl ChatEvidenceMeta {
    /// Membuat metadata tervalidasi. Id harus token aman.
    pub fn new(
        id: &str,
        app: &str,
        keyword: &str,
        captured_at_ms: u64,
        mime: &str,
        bytes: u64,
    ) -> Result<Self, MediaError> {
        let meta = Self {
            id: id.to_string(),
            app: clean_label(app),
            keyword: clean_label(keyword),
            captured_at_ms,
            mime: mime.to_lowercase(),
            bytes,
        };
        meta.validate()?;
        Ok(meta)
    }

    pub fn validate(&self) -> Result<(), MediaError> {
        if !valid_id(&self.id) || self.app.is_empty() || self.keyword.is_empty() {
            return Err(MediaError::InvalidId);
        }
        if !CHAT_EVIDENCE_MIMES.contains(&self.mime.as_str()) {
            return Err(MediaError::UnsupportedMime);
        }
        if self.bytes == 0 || self.bytes > MAX_CHAT_EVIDENCE_BYTES {
            return Err(MediaError::InvalidLimit);
        }
        Ok(())
    }

    /// True bila bukti sudah melewati retensi dan harus dihapus.
    pub fn is_expired(&self, now_ms: u64) -> bool {
        now_ms.saturating_sub(self.captured_at_ms) >= CHAT_EVIDENCE_RETENTION_MS
    }
}

/// True hanya bila kata kunci cocok dan consent bukti obrolan aktif.
pub fn capture_allowed(
    consent: Option<&ConsentRecord>,
    keyword_matched: bool,
    now_ms: u64,
) -> bool {
    keyword_matched
        && matches!(consent, Some(c) if c.kind == ConsentKind::ChatEvidence && c.is_active(now_ms))
}

/// Membuang bukti kedaluwarsa; mengembalikan jumlahnya. Pemanggil lalu
/// menghapus record dengan id tersebut dari storage.
pub fn prune_expired(metas: &mut Vec<ChatEvidenceMeta>, now_ms: u64) -> usize {
    let before = metas.len();
    metas.retain(|meta| !meta.is_expired(now_ms));
    before - metas.len()
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_ID_LEN
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn clean_label(value: &str) -> String {
    value
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_CHAT_LABEL_CHARS)
        .collect::<String>()
        .trim()
        .to_string()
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
    fn no_capture_without_active_consent() {
        let now = 10_000;
        assert!(!capture_allowed(None, true, now));
        assert!(!capture_allowed(
            Some(&consent(ConsentKind::ChatEvidence, 0, Some(5_000))),
            true,
            now
        ));
        // Consent untuk hal lain tidak membuka tangkapan.
        assert!(!capture_allowed(
            Some(&consent(ConsentKind::SilentMode, 0, None)),
            true,
            now
        ));
        // Tanpa kecocokan kata kunci tidak ada tangkapan.
        assert!(!capture_allowed(
            Some(&consent(ConsentKind::ChatEvidence, 0, None)),
            false,
            now
        ));
        assert!(capture_allowed(
            Some(&consent(ConsentKind::ChatEvidence, 0, None)),
            true,
            now
        ));
    }

    #[test]
    fn evidence_expires_after_thirty_days() {
        let meta = ChatEvidenceMeta::new("e1", "chatgpt", "judi", 1_000, "image/jpeg", 10).unwrap();
        assert!(!meta.is_expired(1_000 + CHAT_EVIDENCE_RETENTION_MS - 1));
        assert!(meta.is_expired(1_000 + CHAT_EVIDENCE_RETENTION_MS));
    }

    #[test]
    fn prune_removes_only_expired() {
        let mut metas = vec![
            ChatEvidenceMeta::new("old", "a", "x", 0, "image/png", 1).unwrap(),
            ChatEvidenceMeta::new("new", "b", "y", CHAT_EVIDENCE_RETENTION_MS, "image/png", 1)
                .unwrap(),
        ];
        assert_eq!(prune_expired(&mut metas, CHAT_EVIDENCE_RETENTION_MS + 1), 1);
        assert_eq!(metas.len(), 1);
        assert_eq!(metas[0].id, "new");
    }

    #[test]
    fn metadata_rejects_bad_id_mime_and_size() {
        assert_eq!(
            ChatEvidenceMeta::new("a/b", "app", "kw", 0, "image/png", 1),
            Err(MediaError::InvalidId)
        );
        assert_eq!(
            ChatEvidenceMeta::new("e1", "app", "kw", 0, "text/html", 1),
            Err(MediaError::UnsupportedMime)
        );
        assert_eq!(
            ChatEvidenceMeta::new("e1", "app", "kw", 0, "image/png", 0),
            Err(MediaError::InvalidLimit)
        );
        assert_eq!(
            ChatEvidenceMeta::new(
                "e1",
                "app",
                "kw",
                0,
                "image/png",
                MAX_CHAT_EVIDENCE_BYTES + 1
            ),
            Err(MediaError::InvalidLimit)
        );
    }

    #[test]
    fn labels_lose_control_characters() {
        let meta = ChatEvidenceMeta::new("e1", "a\nb", "k\0w", 0, "image/png", 1).unwrap();
        assert_eq!(meta.app, "ab");
        assert_eq!(meta.keyword, "kw");
    }
}
