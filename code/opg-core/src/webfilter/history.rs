//! Agregasi kunjungan domain di ponsel sebelum dikirim ke dashboard.

use crate::webfilter::model::WebVisit;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};

/// Batas domain di antrean; entri dengan waktu terlama dibuang lebih dulu.
pub const MAX_DOMAINS: usize = 500;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
struct VisitCount {
    count: u32,
    time_ms: u64,
}

#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
struct QueueState {
    visits: BTreeMap<String, VisitCount>,
}

impl QueueState {
    fn record(&mut self, domain: String, time_ms: u64) {
        let entry = self
            .visits
            .entry(domain)
            .or_insert(VisitCount { count: 0, time_ms });
        entry.count = entry.count.saturating_add(1);
        entry.time_ms = entry.time_ms.max(time_ms);
        while self.visits.len() > MAX_DOMAINS {
            let oldest = self
                .visits
                .iter()
                .min_by_key(|(_, visit)| visit.time_ms)
                .map(|(domain, _)| domain.clone());
            match oldest {
                Some(domain) => {
                    self.visits.remove(&domain);
                }
                None => break,
            }
        }
    }

    fn visits(&self) -> Vec<WebVisit> {
        self.visits
            .iter()
            .map(|(domain, visit)| WebVisit {
                domain: domain.clone(),
                count: visit.count,
                time_ms: visit.time_ms,
            })
            .collect()
    }
}

/// Antrean agregat yang dipegang agen Android; state JSON kecil di prefs.
#[derive(uniffi::Object)]
pub struct VisitQueue {
    state: Mutex<QueueState>,
}

#[uniffi::export]
impl VisitQueue {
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

    /// Tambah satu kunjungan; hitungan dan waktu terakhir diperbarui.
    pub fn record(&self, domain: String, time_ms: u64) {
        self.lock().record(domain, time_ms);
    }

    pub fn visits(&self) -> Vec<WebVisit> {
        self.lock().visits()
    }

    pub fn len(&self) -> u32 {
        self.lock().visits.len() as u32
    }

    pub fn is_empty(&self) -> bool {
        self.lock().visits.is_empty()
    }

    pub fn clear(&self) {
        *self.lock() = QueueState::default();
    }
}

impl VisitQueue {
    fn lock(&self) -> MutexGuard<'_, QueueState> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeats_collapse_into_one_visit() {
        let queue = VisitQueue::new();
        queue.record("contoh.com".into(), 10);
        queue.record("contoh.com".into(), 20);
        let visits = queue.visits();
        assert_eq!(visits.len(), 1);
        assert_eq!(visits[0].count, 2);
        assert_eq!(visits[0].time_ms, 20);
    }

    #[test]
    fn caps_at_the_limit_dropping_the_oldest() {
        let queue = VisitQueue::new();
        for i in 0..(MAX_DOMAINS as u64 + 5) {
            queue.record(format!("d{i}.com"), i);
        }
        assert_eq!(queue.len(), MAX_DOMAINS as u32);
        let visits = queue.visits();
        assert!(!visits.iter().any(|v| v.domain == "d0.com"));
        assert!(visits.iter().any(|v| v.domain == "d5.com"));
    }

    #[test]
    fn json_round_trips_and_bad_json_is_ignored() {
        let queue = VisitQueue::new();
        queue.record("contoh.com".into(), 10);
        let json = queue.to_json();
        let restored = VisitQueue::new();
        restored.load_json(json);
        assert_eq!(restored.visits(), queue.visits());
        restored.load_json("bukan json".into());
        assert_eq!(restored.visits(), queue.visits());
    }

    #[test]
    fn clear_empties_the_queue() {
        let queue = VisitQueue::new();
        queue.record("contoh.com".into(), 10);
        queue.clear();
        assert!(queue.visits().is_empty());
        assert_eq!(queue.to_json(), r#"{"visits":{}}"#);
    }
}
