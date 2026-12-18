//! Metadata notifikasi dan SMS tanpa isi pesan.
//!
//! Tipe di sini sengaja tidak punya field untuk judul, teks, atau isi pesan.
//! Shim Android hanya menghitung notifikasi per paket dan menandai nomor
//! terblokir; tidak pernah membaca isi.

pub mod audit;
pub mod blocked;
pub mod content;
pub mod remote;

use crate::policy::matcher::same_number;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};

/// Batas paket di antrean; entri dengan waktu terlama dibuang lebih dulu.
pub const MAX_PACKAGES: usize = 200;

/// Panjang maksimum nama paket Android.
pub const MAX_PACKAGE_LEN: usize = 128;

/// Ringkasan notifikasi satu paket aplikasi.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct NotificationMeta {
    pub package: String,
    pub count: u32,
    pub muted: bool,
    pub time_ms: u64,
}

/// Satu baris metadata SMS. Tidak ada field untuk isi pesan.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct SmsMeta {
    /// Id baris di penyedia SMS. Dipakai untuk meminta isi satu pesan.
    #[serde(default)]
    pub id: String,
    pub address: String,
    /// received atau sent.
    pub kind: String,
    pub time_ms: u64,
    #[serde(default)]
    pub blocked: bool,
}

/// Kesalahan metadata.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum EventsError {
    #[error("nama paket tidak valid")]
    InvalidPackage,
    #[error("jenis SMS tidak valid")]
    InvalidKind,
    #[error("nomor tidak valid")]
    InvalidAddress,
    #[error("permintaan isi pesan tidak valid")]
    InvalidRequest,
    #[error("catatan upaya blokir tidak valid")]
    InvalidBlockedAttempt,
    #[error("permintaan sesi jarak jauh tidak valid")]
    InvalidRemote,
}

/// Nama paket Android yang wajar: 1..=128 karakter, tanpa spasi atau kontrol.
pub fn valid_package(package: &str) -> bool {
    !package.is_empty()
        && package.len() <= MAX_PACKAGE_LEN
        && package
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_')
}

impl SmsMeta {
    /// Bentuk metadata dari kolom yang diizinkan saja.
    pub fn new(
        id: &str,
        address: &str,
        kind: &str,
        time_ms: u64,
        blocked: bool,
    ) -> Result<Self, EventsError> {
        if id.is_empty() || id.len() > 64 || !id.chars().all(|c| c.is_ascii_digit()) {
            return Err(EventsError::InvalidRequest);
        }
        if kind != "received" && kind != "sent" {
            return Err(EventsError::InvalidKind);
        }
        let address = address.trim();
        if address.is_empty() || address.len() > 64 || address.chars().any(|c| c.is_control()) {
            return Err(EventsError::InvalidAddress);
        }
        Ok(Self {
            id: id.to_string(),
            address: address.to_string(),
            kind: kind.to_string(),
            time_ms,
            blocked,
        })
    }
}

/// Nomor yang cocok dengan daftar blokir, memakai normalisasi yang sama
/// dengan penyaringan panggilan.
pub fn blacklisted_number(number: &str, blocked: &[String]) -> Option<String> {
    blocked
        .iter()
        .find(|entry| same_number(entry, number))
        .cloned()
}

#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
struct CountState {
    count: u32,
    muted: bool,
    time_ms: u64,
}

#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
struct QueueState {
    packages: BTreeMap<String, CountState>,
}

impl QueueState {
    fn record(&mut self, package: String, muted: bool, time_ms: u64) {
        let entry = self.packages.entry(package).or_default();
        entry.count = entry.count.saturating_add(1);
        entry.muted = muted;
        entry.time_ms = entry.time_ms.max(time_ms);
        while self.packages.len() > MAX_PACKAGES {
            let oldest = self
                .packages
                .iter()
                .min_by_key(|(_, entry)| entry.time_ms)
                .map(|(package, _)| package.clone());
            match oldest {
                Some(package) => {
                    self.packages.remove(&package);
                }
                None => break,
            }
        }
    }

    fn entries(&self) -> Vec<NotificationMeta> {
        self.packages
            .iter()
            .map(|(package, entry)| NotificationMeta {
                package: package.clone(),
                count: entry.count,
                muted: entry.muted,
                time_ms: entry.time_ms,
            })
            .collect()
    }
}

/// Antrean ringkasan notifikasi yang dipegang agen Android; state JSON kecil
/// di prefs. Hanya diisi bila kapabilitas `notifications` menyala.
#[derive(uniffi::Object)]
pub struct NotificationQueue {
    state: Mutex<QueueState>,
}

#[uniffi::export]
impl NotificationQueue {
    #[uniffi::constructor]
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(QueueState::default()),
        })
    }

    /// Muat state tersimpan. JSON rusak mempertahankan state lama.
    pub fn load_json(&self, json: String) {
        if let Ok(parsed) = serde_json::from_str(&json) {
            *self.lock() = parsed;
        }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(&*self.lock()).unwrap_or_else(|_| "{}".to_string())
    }

    /// Catat satu notifikasi. Nama paket tidak valid diabaikan (false).
    pub fn record(&self, package: String, muted: bool, time_ms: u64) -> bool {
        if !valid_package(&package) {
            return false;
        }
        self.lock().record(package, muted, time_ms);
        true
    }

    pub fn entries(&self) -> Vec<NotificationMeta> {
        self.lock().entries()
    }

    pub fn len(&self) -> u32 {
        self.lock().packages.len() as u32
    }

    pub fn is_empty(&self) -> bool {
        self.lock().packages.is_empty()
    }

    pub fn clear(&self) {
        self.lock().packages.clear();
    }
}

impl NotificationQueue {
    fn lock(&self) -> MutexGuard<'_, QueueState> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl Default for NotificationQueue {
    fn default() -> Self {
        Self {
            state: Mutex::new(QueueState::default()),
        }
    }
}

/// Panjang maksimum nama kategori yang disimpan.
pub const MAX_CATEGORY_LEN: usize = 64;

/// Jumlah kejadian per kategori. Tidak ada field URL, domain, atau isi.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct CategoryCount {
    pub category: String,
    pub count: u32,
}

/// Kategori aman dari satu alasan blokir.
///
/// Hanya huruf kecil, angka, `-`, dan `_` yang diterima. Teks lain (URL, path,
/// query, isi pesan) ditolak, sehingga laporan tidak pernah membawa URL.
#[uniffi::export]
pub fn category_of(reason: &str) -> Option<String> {
    let reason = reason.trim().to_lowercase();
    let category: String = reason
        .chars()
        .map(|c| if c == ' ' { '_' } else { c })
        .collect();
    if category.is_empty() || category.len() > MAX_CATEGORY_LEN {
        return None;
    }
    if !category
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return None;
    }
    Some(category)
}

/// Agregasi alasan blokir per kategori, urut nama.
///
/// Pemanggil menyerahkan kategori, bukan URL. Alasan yang tidak lolos
/// [`category_of`] dibuang dan tidak pernah disimpan.
#[uniffi::export]
pub fn aggregate_categories(reasons: Vec<String>) -> Vec<CategoryCount> {
    let mut counts: BTreeMap<String, u32> = BTreeMap::new();
    for reason in reasons {
        if let Some(category) = category_of(&reason) {
            let entry = counts.entry(category).or_default();
            *entry = entry.saturating_add(1);
        }
    }
    counts
        .into_iter()
        .map(|(category, count)| CategoryCount { category, count })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeats_collapse_into_one_package() {
        let queue = NotificationQueue::new();
        assert!(queue.record("com.contoh".into(), false, 10));
        assert!(queue.record("com.contoh".into(), true, 20));
        let entries = queue.entries();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].count, 2);
        assert!(entries[0].muted);
        assert_eq!(entries[0].time_ms, 20);
    }

    #[test]
    fn invalid_package_is_ignored() {
        let queue = NotificationQueue::new();
        assert!(!queue.record("".into(), false, 1));
        assert!(!queue.record("com.contoh pesan rahasia".into(), false, 1));
        assert!(!queue.record("x".repeat(MAX_PACKAGE_LEN + 1), false, 1));
        assert!(queue.is_empty());
    }

    #[test]
    fn json_state_round_trips_and_survives_garbage() {
        let queue = NotificationQueue::new();
        queue.record("com.contoh".into(), false, 7);
        let json = queue.to_json();
        let restored = NotificationQueue::new();
        restored.load_json(json);
        assert_eq!(restored.entries(), queue.entries());
        restored.load_json("bukan json".into());
        assert_eq!(restored.entries(), queue.entries());
    }

    #[test]
    fn caps_at_the_limit_dropping_the_oldest() {
        let queue = NotificationQueue::new();
        for i in 0..(MAX_PACKAGES as u64 + 5) {
            queue.record(format!("p{i}"), false, i);
        }
        assert_eq!(queue.len(), MAX_PACKAGES as u32);
        let entries = queue.entries();
        assert!(!entries.iter().any(|e| e.package == "p0"));
        assert!(entries.iter().any(|e| e.package == "p5"));
    }

    #[test]
    fn notification_json_has_only_metadata_keys() {
        let queue = NotificationQueue::new();
        queue.record("com.contoh".into(), true, 3);
        let value: serde_json::Value =
            serde_json::from_str(&queue.to_json()).expect("state harus JSON");
        let keys: Vec<&str> = value["packages"]["com.contoh"]
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(keys, vec!["count", "muted", "time_ms"]);
    }

    #[test]
    fn sms_meta_has_no_content_keys() {
        let meta = SmsMeta::new("1", "+6281", "received", 5, true).unwrap();
        let value = serde_json::to_value(&meta).unwrap();
        let mut keys: Vec<&str> = value
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(keys, vec!["address", "blocked", "id", "kind", "time_ms"]);
        for forbidden in ["text", "title", "body", "message", "content", "subject"] {
            assert!(!value.as_object().unwrap().contains_key(forbidden));
        }
    }

    #[test]
    fn sms_meta_rejects_non_numeric_id() {
        assert_eq!(
            SmsMeta::new("", "+6281", "received", 5, false),
            Err(EventsError::InvalidRequest)
        );
        assert_eq!(
            SmsMeta::new("a/b", "+6281", "received", 5, false),
            Err(EventsError::InvalidRequest)
        );
    }

    #[test]
    fn sms_meta_rejects_unknown_kind_and_bad_address() {
        assert_eq!(
            SmsMeta::new("1", "+6281", "draft", 5, false),
            Err(EventsError::InvalidKind)
        );
        assert_eq!(
            SmsMeta::new("1", "  ", "received", 5, false),
            Err(EventsError::InvalidAddress)
        );
        assert_eq!(
            SmsMeta::new("1", "+62\n81", "received", 5, false),
            Err(EventsError::InvalidAddress)
        );
        assert!(SmsMeta::new("1", "+6281", "sent", 5, false).is_ok());
    }

    #[test]
    fn blacklist_matches_by_the_shared_number_rules() {
        let blocked = vec!["+62 812-3456-7890".to_string()];
        assert_eq!(
            blacklisted_number("081234567890", &blocked),
            Some("+62 812-3456-7890".to_string())
        );
        assert_eq!(blacklisted_number("+6281", &blocked), None);
        assert_eq!(
            blacklisted_number("12345", &["12345".to_string()]),
            Some("12345".to_string())
        );
        assert_eq!(blacklisted_number("12345", &[]), None);
    }

    #[test]
    fn aggregation_never_keeps_a_url() {
        let counts = aggregate_categories(vec![
            "pornography".into(),
            "pornography".into(),
            "time_limit_exceeded".into(),
            "https://example.com/private?q=1".into(),
            "chat:secret message".into(),
            "  ".into(),
            "x".repeat(MAX_CATEGORY_LEN + 1),
        ]);
        assert_eq!(
            counts,
            vec![
                CategoryCount {
                    category: "pornography".into(),
                    count: 2
                },
                CategoryCount {
                    category: "time_limit_exceeded".into(),
                    count: 1
                },
            ]
        );
        let json = serde_json::to_string(&counts).unwrap();
        assert!(!json.contains("example.com"));
        assert!(!json.contains("secret"));
        assert!(!json.contains("http"));
    }

    #[test]
    fn category_accepts_only_safe_tokens() {
        assert_eq!(category_of(" Downtime "), Some("downtime".into()));
        assert_eq!(category_of("blocked_app"), Some("blocked_app".into()));
        assert_eq!(category_of("a/b"), None);
        assert_eq!(category_of("a?b"), None);
        assert_eq!(category_of("a b"), Some("a_b".into()));
        assert_eq!(category_of(""), None);
    }
}
