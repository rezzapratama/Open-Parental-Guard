//! Audit log perubahan kebijakan yang terlihat orang tua.
//!
//! Catatan hanya memuat aksi, pelaku, ringkasan pendek, dan waktu. Isi pesan,
//! URL lengkap, atau data lokasi tidak boleh masuk ringkasan; pemanggil
//! menyerahkan nama kebijakan, bukan konten anak.

use serde::{Deserialize, Serialize};

/// Batas jumlah catatan yang disimpan. Yang tertua dibuang lebih dulu.
pub const MAX_AUDIT_ENTRIES: usize = 500;
/// Batas panjang satu field teks.
pub const MAX_FIELD_CHARS: usize = 120;

/// Satu perubahan kebijakan.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct AuditEntry {
    /// Token aksi, misalnya `exception.approve` atau `apps.block`.
    pub action: String,
    /// Siapa yang mengubah: `parent`, `child`, atau `system`.
    pub actor: String,
    /// Ringkasan singkat tanpa konten anak.
    pub summary: String,
    pub time_ms: u64,
}

/// Log audit berbatas, terbaru di akhir.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct AuditLog {
    entries: Vec<AuditEntry>,
}

impl AuditLog {
    pub fn new() -> Self {
        Self::default()
    }

    /// Menambah catatan. Aksi tidak valid ditolak dan tidak disimpan.
    ///
    /// Aksi harus token aman: huruf kecil, angka, titik, garis bawah, atau
    /// tanda hubung. Ringkasan dipotong dan karakter kendali dibuang.
    pub fn record(&mut self, action: &str, actor: &str, summary: &str, time_ms: u64) -> bool {
        let action = action.trim();
        if !valid_token(action) {
            return false;
        }
        self.entries.push(AuditEntry {
            action: action.to_string(),
            actor: clean(actor),
            summary: clean(summary),
            time_ms,
        });
        if self.entries.len() > MAX_AUDIT_ENTRIES {
            let excess = self.entries.len() - MAX_AUDIT_ENTRIES;
            self.entries.drain(0..excess);
        }
        true
    }

    /// Semua catatan, terlama sampai terbaru.
    pub fn entries(&self) -> &[AuditEntry] {
        &self.entries
    }

    /// `limit` catatan terbaru, terbaru lebih dulu.
    pub fn recent(&self, limit: usize) -> Vec<AuditEntry> {
        self.entries.iter().rev().take(limit).cloned().collect()
    }

    /// Membuang catatan yang lebih lama dari `cutoff_ms`; mengembalikan jumlahnya.
    pub fn prune_before(&mut self, cutoff_ms: u64) -> usize {
        let before = self.entries.len();
        self.entries.retain(|entry| entry.time_ms >= cutoff_ms);
        before - self.entries.len()
    }
}

fn valid_token(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_FIELD_CHARS
        && value
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '_' | '-'))
}

/// Membuang karakter kendali dan memotong field ke batas.
fn clean(value: &str) -> String {
    value
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_FIELD_CHARS)
        .collect::<String>()
        .trim()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_are_bounded_and_newest_first() {
        let mut log = AuditLog::new();
        for i in 0..(MAX_AUDIT_ENTRIES + 5) {
            assert!(log.record("apps.block", "parent", &format!("app {i}"), i as u64));
        }
        assert_eq!(log.entries().len(), MAX_AUDIT_ENTRIES);
        assert_eq!(log.entries().first().unwrap().summary, "app 5");
        let recent = log.recent(2);
        assert_eq!(recent[0].summary, format!("app {}", MAX_AUDIT_ENTRIES + 4));
        assert_eq!(recent[1].summary, format!("app {}", MAX_AUDIT_ENTRIES + 3));
    }

    #[test]
    fn invalid_actions_are_dropped() {
        let mut log = AuditLog::new();
        assert!(!log.record("", "parent", "x", 1));
        assert!(!log.record("Apps Block", "parent", "x", 1));
        assert!(!log.record("apps/block", "parent", "x", 1));
        assert!(!log.record("https://example.com", "parent", "x", 1));
        assert!(log.entries().is_empty());
    }

    #[test]
    fn summaries_lose_control_characters_and_excess_length() {
        let mut log = AuditLog::new();
        assert!(log.record(
            "exception.reject",
            "parent",
            &format!("a\nb{}", "x".repeat(500)),
            1
        ));
        let entry = &log.entries()[0];
        assert!(!entry.summary.contains('\n'));
        assert_eq!(entry.summary.chars().count(), MAX_FIELD_CHARS);
    }

    #[test]
    fn prune_removes_only_older_entries() {
        let mut log = AuditLog::new();
        log.record("apps.block", "parent", "a", 10);
        log.record("apps.unblock", "parent", "b", 20);
        assert_eq!(log.prune_before(15), 1);
        assert_eq!(log.entries().len(), 1);
        assert_eq!(log.entries()[0].time_ms, 20);
    }

    #[test]
    fn survives_a_json_round_trip() {
        let mut log = AuditLog::new();
        log.record("retention.set", "parent", "event=30", 7);
        let json = serde_json::to_string(&log).unwrap();
        assert_eq!(serde_json::from_str::<AuditLog>(&json).unwrap(), log);
    }
}
