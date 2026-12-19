//! Mesin kebijakan bersama: model aturan, parser ketat, matcher, dan keputusan.

pub mod decision;
pub mod exception;
pub mod matcher;
pub mod model;
pub mod parse;

use crate::policy::exception::TemporaryException;
use crate::policy::matcher::DomainMatcher;
use crate::policy::model::{
    AppDecision, CallDecision, DomainDecision, FamilyRules, PolicyError, Weekday,
};
use crate::policy::parse::parse_rules_json;
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub(crate) struct State {
    pub(crate) rules: FamilyRules,
    pub(crate) downtime_latch: Option<u64>,
    pub(crate) domain_matcher: DomainMatcher,
    pub(crate) exceptions: Vec<TemporaryException>,
}

/// Objek stateful yang memegang snapshot aturan berlaku.
#[derive(uniffi::Object)]
pub struct PolicyEngine {
    state: Mutex<State>,
}

#[uniffi::export]
impl PolicyEngine {
    #[uniffi::constructor]
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(State::default()),
        })
    }

    /// Ganti seluruh aturan. Payload tidak valid tidak mengubah snapshot.
    pub fn replace_rules_json(&self, json: String) -> Result<(), PolicyError> {
        let rules = parse_rules_json(&json)?;
        let domain_matcher =
            DomainMatcher::with_categories(&rules.blocked_domains, &rules.domain_categories);
        let mut state = self.lock();
        state.rules = rules;
        state.domain_matcher = domain_matcher;
        state.downtime_latch = None;
        Ok(())
    }

    /// Kosongkan aturan dan latch.
    pub fn clear(&self) {
        let mut state = self.lock();
        state.rules = FamilyRules::default();
        state.domain_matcher = DomainMatcher::default();
        state.downtime_latch = None;
    }

    /// Salinan snapshot aturan berlaku.
    pub fn rules(&self) -> FamilyRules {
        self.lock().rules.clone()
    }

    /// Keputusan untuk satu paket aplikasi.
    pub fn decide_app(
        &self,
        package: String,
        used_ms_today: u64,
        local_minute: u32,
        weekday: Weekday,
        monotonic_ms: u64,
    ) -> AppDecision {
        self.lock()
            .decide_app(&package, used_ms_today, local_minute, weekday, monotonic_ms)
    }

    /// Keputusan dengan waktu dinding, sehingga pengecualian sementara berlaku.
    pub fn decide_app_at(
        &self,
        package: String,
        used_ms_today: u64,
        local_minute: u32,
        weekday: Weekday,
        monotonic_ms: u64,
        now_ms: u64,
    ) -> AppDecision {
        self.lock().decide_app_at(
            &package,
            used_ms_today,
            local_minute,
            weekday,
            monotonic_ms,
            now_ms,
        )
    }

    /// Peringatan 5 menit sebelum batas harian habis.
    pub fn warning_due(&self, package: String, used_ms_today: u64) -> bool {
        self.lock().warning_due(&package, used_ms_today)
    }

    /// Beri pengecualian sementara untuk satu paket.
    pub fn grant_exception(
        &self,
        package: String,
        now_ms: u64,
        duration_ms: u64,
    ) -> Result<(), PolicyError> {
        let exception = TemporaryException::grant(&package, now_ms, duration_ms)?;
        let mut state = self.lock();
        state.prune_exceptions(now_ms);
        state.exceptions.push(exception);
        Ok(())
    }

    /// true jika ada pengecualian aktif.
    pub fn has_exception(&self, package: String, now_ms: u64) -> bool {
        self.lock().has_active_exception(&package, now_ms)
    }

    /// Keputusan untuk satu teks domain atau URL.
    pub fn check_domain(&self, text: String) -> DomainDecision {
        self.lock().domain_matcher.check_domain(&text)
    }

    /// Keputusan domain dengan keberadaan daftar filter diketahui.
    ///
    /// Tanpa daftar sama sekali, semua akses diblokir kecuali domain yang
    /// selalu diizinkan orang tua (FR-015, gagal tertutup).
    pub fn check_domain_with_list(&self, text: String, list_available: bool) -> DomainDecision {
        let state = self.lock();
        let decision = state.domain_matcher.check_domain(&text);
        if decision.blocked || list_available {
            return decision;
        }
        match crate::webfilter::domain::normalize_domain(&text) {
            Some(host) => {
                let always_allowed = state.rules.always_allowed.iter().any(|allowed| {
                    let allowed = allowed.trim().trim_start_matches("www.").to_lowercase();
                    !allowed.is_empty()
                        && (host == allowed || host.ends_with(&format!(".{allowed}")))
                });
                DomainDecision {
                    blocked: !always_allowed,
                    host,
                    matched_domain: None,
                    category: None,
                }
            }
            None => decision,
        }
    }

    /// Keputusan untuk satu nomor panggilan masuk.
    pub fn should_reject_call(&self, number: Option<String>) -> CallDecision {
        let rules = self.lock().rules.call_rules.clone();
        matcher::reject_call(number.as_deref(), &rules)
    }

    /// Nomor ada di daftar blokir panggilan; dipakai juga untuk menandai SMS.
    pub fn number_blocked(&self, number: String) -> bool {
        let blocked = self.lock().rules.call_rules.blocked.clone();
        blocked
            .iter()
            .any(|entry| matcher::same_number(entry, &number))
    }

    /// Kata kunci asli yang cocok dengan teks, tanpa duplikat.
    pub fn find_keywords(&self, text: String) -> Vec<String> {
        let keywords = self.lock().rules.keywords.clone();
        matcher::find_keywords(&text, &keywords)
    }
}

impl PolicyEngine {
    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_payload_replaces_rules() {
        let engine = PolicyEngine::new();
        engine
            .replace_rules_json(r#"{"keywords": ["judi"]}"#.into())
            .expect("payload valid harus diterima");
        assert_eq!(engine.rules().keywords, vec!["judi"]);
    }

    #[test]
    fn domain_categories_reach_the_decision() {
        let engine = PolicyEngine::new();
        engine
            .replace_rules_json(
                r#"{"blocked_domains": ["porno.example"], "domain_categories": {"porno.example": "adult"}}"#
                    .into(),
            )
            .expect("payload valid harus diterima");
        let decision = engine.check_domain("m.porno.example".into());
        assert!(decision.blocked);
        assert_eq!(decision.category.as_deref(), Some("adult"));
    }

    #[test]
    fn domain_without_filter_list_fails_closed_but_keeps_always_allowed() {
        let engine = PolicyEngine::new();
        engine
            .replace_rules_json(
                r#"{"blocked_domains": ["porno.example"], "always_allowed": ["sekolah.example"]}"#
                    .into(),
            )
            .expect("payload valid harus diterima");
        assert!(
            engine
                .check_domain_with_list("porno.example".into(), false)
                .blocked
        );
        assert!(
            engine
                .check_domain_with_list("berita.example".into(), false)
                .blocked
        );
        assert!(
            !engine
                .check_domain_with_list("sekolah.example".into(), false)
                .blocked
        );
        // Dengan daftar tersedia, domain lain tidak diblokir.
        assert!(
            !engine
                .check_domain_with_list("berita.example".into(), true)
                .blocked
        );
    }

    #[test]
    fn blocked_number_matches_normalized_digits() {
        let engine = PolicyEngine::new();
        engine
            .replace_rules_json(r#"{"call_rules": {"blocked": ["+62 812-3456-7890"]}}"#.into())
            .expect("payload valid harus diterima");
        assert!(engine.number_blocked("081234567890".into()));
        assert!(!engine.number_blocked("+6281".into()));
    }

    #[test]
    fn invalid_payload_keeps_old_rules() {
        let engine = PolicyEngine::new();
        engine
            .replace_rules_json(r#"{"keywords": ["judi"]}"#.into())
            .expect("payload valid harus diterima");
        assert_eq!(
            engine.replace_rules_json(r#"{"time_limits": {"a": -1}}"#.into()),
            Err(PolicyError::InvalidValue)
        );
        assert_eq!(engine.rules().keywords, vec!["judi"]);
    }

    #[test]
    fn clear_resets_rules_and_latch() {
        let engine = PolicyEngine::new();
        engine
            .replace_rules_json(r#"{"keywords": ["judi"]}"#.into())
            .expect("payload valid harus diterima");
        engine.lock().downtime_latch = Some(42);
        engine.clear();
        assert_eq!(engine.rules(), FamilyRules::default());
        assert_eq!(engine.lock().downtime_latch, None);
    }

    #[test]
    fn replace_clears_latch() {
        let engine = PolicyEngine::new();
        engine.lock().downtime_latch = Some(42);
        engine
            .replace_rules_json(r#"{"keywords": ["judi"]}"#.into())
            .expect("payload valid harus diterima");
        assert_eq!(engine.lock().downtime_latch, None);
    }

    #[test]
    fn rules_returns_independent_snapshot() {
        let engine = PolicyEngine::new();
        engine
            .replace_rules_json(r#"{"keywords": ["judi"]}"#.into())
            .expect("payload valid harus diterima");
        let snapshot = engine.rules();
        engine
            .replace_rules_json(r#"{"keywords": ["slot"]}"#.into())
            .expect("payload valid harus diterima");
        assert_eq!(snapshot.keywords, vec!["judi"]);
        assert_eq!(engine.rules().keywords, vec!["slot"]);
    }
}
