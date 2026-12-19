//! Pencocokan murni: domain, nomor panggilan, dan kata kunci.
//!
//! Semua fungsi di sini tanpa state Android, sehingga hasilnya sama di Rust,
//! JVM, dan dashboard.

use crate::policy::model::{CallDecision, CallReason, CallRules, DomainDecision};
use std::collections::{HashMap, HashSet};
use unicode_normalization::char::is_combining_mark;
use unicode_normalization::UnicodeNormalization;
use unicode_script::{Script, UnicodeScript};

/// Ambil host dari teks URL bar. Kembalikan string kosong bila tidak ada.
pub fn extract_host(text: &str) -> String {
    let mut s = text.trim().to_lowercase();
    if s.is_empty() {
        return String::new();
    }
    if let Some(pos) = s.find("://") {
        s = s[pos + 3..].to_string();
    }
    for separator in ['/', '?', '#'] {
        if let Some(pos) = s.find(separator) {
            s.truncate(pos);
        }
    }
    if let Some(pos) = s.find(' ') {
        s.truncate(pos);
    }
    if let Some(pos) = s.rfind('@') {
        s = s[pos + 1..].to_string();
    }
    if let Some(pos) = s.find(':') {
        s.truncate(pos);
    }
    s.strip_prefix("www.").unwrap_or(&s).to_string()
}

/// Himpunan domain terkompilasi untuk pencocokan cepat.
///
/// Satu host diperiksa terhadap dirinya dan setiap sufiks label. Biaya
/// O(jumlah label), bukan O(jumlah domain).
#[derive(Clone, Debug, Default)]
pub struct DomainMatcher {
    domains: HashSet<String>,
    categories: HashMap<String, String>,
}

impl DomainMatcher {
    pub fn new(blocked: &[String]) -> Self {
        Self::with_categories(blocked, &HashMap::new())
    }

    pub fn with_categories(blocked: &[String], categories: &HashMap<String, String>) -> Self {
        let categories = categories
            .iter()
            .map(|(domain, label)| (domain.trim().to_lowercase(), label.clone()))
            .collect();
        let domains = blocked
            .iter()
            .filter_map(|raw| {
                let normalized = raw.trim().to_lowercase();
                let domain = normalized
                    .trim_end_matches('.')
                    .strip_prefix("www.")
                    .unwrap_or(normalized.trim_end_matches('.'));
                (!domain.is_empty()).then(|| domain.to_string())
            })
            .collect();
        Self {
            domains,
            categories,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.domains.is_empty()
    }

    /// Kembalikan domain terpanjang yang cocok dengan host.
    pub fn matches(&self, host: &str) -> Option<String> {
        let host = host.trim().trim_end_matches('.').to_lowercase();
        let host = host.strip_prefix("www.").unwrap_or(&host);
        if host.is_empty() {
            return None;
        }
        let mut start = 0;
        loop {
            let candidate = &host[start..];
            if self.domains.contains(candidate) {
                return Some(candidate.to_string());
            }
            let pos = host[start..].find('.')?;
            start += pos + 1;
        }
    }

    /// Keputusan domain lengkap untuk satu teks URL bar.
    pub fn check_domain(&self, text: &str) -> DomainDecision {
        let host = extract_host(text);
        let matched_domain = self.matches(&host);
        let category = matched_domain
            .as_ref()
            .and_then(|domain| self.categories.get(domain).cloned());
        DomainDecision {
            blocked: matched_domain.is_some(),
            host,
            matched_domain,
            category,
        }
    }
}

/// Cocokkan host dengan daftar domain. Kembalikan domain yang cocok.
pub fn match_blocked_domain(host: &str, blocked: &[String]) -> Option<String> {
    DomainMatcher::new(blocked).matches(host)
}

/// Keputusan domain lengkap untuk satu teks URL bar.
pub fn check_domain(text: &str, blocked: &[String]) -> DomainDecision {
    DomainMatcher::new(blocked).check_domain(text)
}

fn digits(number: &str) -> String {
    number.chars().filter(|c| c.is_numeric()).collect()
}

/// Nomor sama bila kedua nomor punya minimal 9 digit dan 9 digit terakhirnya
/// sama. Di bawah itu hanya cocok persis, agar kode pendek tidak cocok dengan
/// ekor nomor panjang.
pub fn same_number(a: &str, b: &str) -> bool {
    let da = digits(a);
    let db = digits(b);
    if da.is_empty() || db.is_empty() {
        return false;
    }
    if da.chars().count() >= 9 && db.chars().count() >= 9 {
        let tail = |d: &str| d.chars().skip(d.chars().count() - 9).collect::<String>();
        tail(&da) == tail(&db)
    } else {
        da == db
    }
}

/// Nomor darurat yang selalu lolos, apa pun aturan orang tua.
pub const EMERGENCY_NUMBERS: &[&str] = &["112", "110", "113", "118", "119", "911", "999", "000"];

/// True bila nomor adalah kode darurat yang dikenal.
pub fn is_emergency(number: &str) -> bool {
    let digits: String = number.chars().filter(|c| c.is_ascii_digit()).collect();
    let local = digits.strip_prefix("62").unwrap_or(&digits);
    EMERGENCY_NUMBERS.contains(&local)
}

/// Keputusan panggilan masuk beserta alasannya.
pub fn reject_call(number: Option<&str>, rules: &CallRules) -> CallDecision {
    let hidden = number.is_none_or(|n| !n.chars().any(|c| c.is_numeric()));
    if hidden {
        return CallDecision {
            reject: rules.allowed_only,
            reason: CallReason::HiddenOrInvalid,
        };
    }
    let number = number.unwrap_or_default();
    // Nomor darurat tidak pernah diblokir, termasuk oleh allowed_only.
    if is_emergency(number) {
        return CallDecision {
            reject: false,
            reason: CallReason::Allowed,
        };
    }
    // Daftar izin menang atas daftar blokir.
    if rules
        .allowed
        .iter()
        .any(|allowed| same_number(allowed, number))
    {
        return CallDecision {
            reject: false,
            reason: CallReason::Allowed,
        };
    }
    if rules
        .blocked
        .iter()
        .any(|blocked| same_number(blocked, number))
    {
        return CallDecision {
            reject: true,
            reason: CallReason::BlockedNumber,
        };
    }
    if rules.allowed_only
        && !rules
            .allowed
            .iter()
            .any(|allowed| same_number(allowed, number))
    {
        return CallDecision {
            reject: true,
            reason: CallReason::NotAllowed,
        };
    }
    CallDecision {
        reject: false,
        reason: CallReason::Allowed,
    }
}

/// Normalisasi teks: NFD, buang tanda, huruf kecil, satu spasi, trim.
pub fn normalize(text: &str) -> String {
    let decomposed: String = text
        .nfd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .collect();
    let mut out = String::with_capacity(decomposed.len());
    let mut pending_space = false;
    for c in decomposed.chars() {
        if c.is_whitespace() {
            pending_space = !out.is_empty();
        } else {
            if pending_space {
                out.push(' ');
                pending_space = false;
            }
            out.push(c);
        }
    }
    out
}

fn needs_boundary(c: char) -> bool {
    c.is_alphanumeric()
        && !matches!(
            c.script(),
            Script::Han
                | Script::Hiragana
                | Script::Katakana
                | Script::Thai
                | Script::Lao
                | Script::Khmer
                | Script::Myanmar
        )
}

fn occurs_as_word(haystack: &str, needle: &str) -> bool {
    let check_start = needle.chars().next().is_some_and(needs_boundary);
    let check_end = needle.chars().next_back().is_some_and(needs_boundary);
    let mut from = 0;
    while let Some(pos) = haystack[from..].find(needle) {
        let start = from + pos;
        let end = start + needle.len();
        let start_ok = !check_start
            || start == 0
            || !haystack[..start]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_alphanumeric());
        let end_ok = !check_end
            || end == haystack.len()
            || !haystack[end..]
                .chars()
                .next()
                .is_some_and(|c| c.is_alphanumeric());
        if start_ok && end_ok {
            return true;
        }
        from = start + haystack[start..].chars().next().map_or(1, char::len_utf8);
    }
    false
}

/// Kata kunci asli yang cocok, menurut urutan aturan, tanpa duplikat.
pub fn find_keywords(text: &str, keywords: &[String]) -> Vec<String> {
    let haystack = normalize(text);
    let mut found: Vec<String> = Vec::new();
    for keyword in keywords {
        let needle = normalize(keyword);
        if needle.is_empty()
            || !needle.chars().any(|c| c.is_alphanumeric())
            || found.contains(keyword)
        {
            continue;
        }
        if occurs_as_word(&haystack, &needle) {
            found.push(keyword.clone());
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules(blocked: &[&str], allowed: &[&str], allowed_only: bool) -> CallRules {
        CallRules {
            blocked: blocked.iter().map(|s| s.to_string()).collect(),
            allowed: allowed.iter().map(|s| s.to_string()).collect(),
            allowed_only,
        }
    }

    fn words(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn local_and_international_forms_are_the_same_number() {
        assert!(same_number("+62 812-3456-7890", "081234567890"));
        assert!(same_number("(650) 555-1234", "+16505551234"));
        assert!(!same_number("081234567890", "081234567891"));
    }

    #[test]
    fn short_codes_match_only_exactly() {
        assert!(same_number("1500", "1500"));
        assert!(!same_number("1500", "0811500"));
        assert!(!same_number("112", "08112"));
        // A short code must not match the 9-digit tail of a full number.
        assert!(!same_number("4567890", "+62 812 3456 7890"));
        assert!(same_number("0812 3456 7890", "+62 812 3456 7890"));
    }

    #[test]
    fn text_without_digits_is_never_a_number() {
        assert!(!same_number("Mom", "---"));
        assert!(!same_number("", ""));
    }

    #[test]
    fn no_rules_let_every_call_ring() {
        let none = CallRules::default();
        assert!(!reject_call(Some("+16505551234"), &none).reject);
        assert!(!reject_call(None, &none).reject);
        assert!(!reject_call(Some(""), &none).reject);
    }

    #[test]
    fn emergency_numbers_are_never_blocked() {
        let r = rules(&["112", "911", "110"], &[], true);
        for number in ["112", "+62 112", "911", "110", "119"] {
            let decision = reject_call(Some(number), &r);
            assert!(!decision.reject, "{number} must always ring");
            assert_eq!(decision.reason, CallReason::Allowed, "{number}");
        }
        assert!(reject_call(Some("+6281234567890"), &r).reject);
    }

    #[test]
    fn blocked_numbers_are_rejected_in_any_format() {
        let r = rules(&["0812-3456-7890"], &[], false);
        assert!(reject_call(Some("+6281234567890"), &r).reject);
        assert!(!reject_call(Some("+6281234567899"), &r).reject);
    }

    #[test]
    fn allowed_only_lets_only_listed_numbers_and_hides_nothing() {
        let r = rules(&[], &["+1 650 555 1234"], true);
        assert!(!reject_call(Some("6505551234"), &r).reject);
        assert!(reject_call(Some("6505559999"), &r).reject);
        assert!(reject_call(None, &r).reject);
        assert!(reject_call(Some(""), &r).reject);
    }

    #[test]
    fn allowed_list_is_ignored_until_allowed_only_is_on() {
        let r = rules(&[], &["6505551234"], false);
        assert!(!reject_call(Some("6505559999"), &r).reject);
    }

    #[test]
    fn allow_wins_over_block() {
        let r = rules(&["6505551234"], &["6505551234"], true);
        assert!(!reject_call(Some("6505551234"), &r).reject);
    }

    #[test]
    fn allowed_numbers_win_in_any_format() {
        let r = rules(&["6505551234"], &["+1 650 555 1234"], false);
        let decision = reject_call(Some("6505551234"), &r);
        assert!(!decision.reject);
        assert_eq!(decision.reason, CallReason::Allowed);
    }

    #[test]
    fn matches_ignoring_case_accents_and_spacing() {
        let keywords = words(&["judi online", "cafe"]);
        assert_eq!(
            find_keywords("Main JUDI\n   Online di Café!", &keywords),
            keywords
        );
        assert_eq!(
            find_keywords("ke cafe", &words(&["café"])),
            words(&["café"])
        );
    }

    #[test]
    fn returns_keywords_as_the_parent_wrote_them() {
        assert_eq!(
            find_keywords("jual narkoba", &words(&["Narkoba"])),
            words(&["Narkoba"])
        );
    }

    #[test]
    fn only_whole_words_match() {
        assert!(find_keywords(
            "first class skills; judicial",
            &words(&["ass", "kill", "judi"])
        )
        .is_empty());
        assert_eq!(
            find_keywords("don't kill it", &words(&["kill"])),
            words(&["kill"])
        );
        assert_eq!(find_keywords("kill", &words(&["kill"])), words(&["kill"]));
        assert_eq!(
            find_keywords("film 18+ gratis", &words(&["18+"])),
            words(&["18+"])
        );
    }

    #[test]
    fn a_later_occurrence_counts_when_the_first_is_inside_a_word() {
        assert_eq!(
            find_keywords("skills to kill", &words(&["kill"])),
            words(&["kill"])
        );
    }

    #[test]
    fn scripts_without_spaces_match_inside_a_sentence() {
        assert_eq!(
            find_keywords("我想去赌博了", &words(&["赌博"])),
            words(&["赌博"])
        );
    }

    #[test]
    fn blank_keywords_never_match() {
        assert!(find_keywords("anything at all", &words(&["", "   "])).is_empty());
    }

    #[test]
    fn extract_host_from_url_forms() {
        assert_eq!(extract_host("example.com"), "example.com");
        assert_eq!(
            extract_host("https://www.example.com/path?q=1"),
            "example.com"
        );
        assert_eq!(
            extract_host("http://sub.example.com:8080/x"),
            "sub.example.com"
        );
        assert_eq!(extract_host("   "), "");
        assert_eq!(extract_host("user@example.com"), "example.com");
        assert_eq!(extract_host("example.com cari"), "example.com");
        assert_eq!(extract_host("www."), "");
    }

    #[test]
    fn is_blocked_matches_host_and_subdomains_only() {
        let blocked = words(&["example.com"]);
        assert!(check_domain("example.com", &blocked).blocked);
        assert!(check_domain("m.example.com", &blocked).blocked);
        assert!(!check_domain("notexample.com", &blocked).blocked);
        assert!(!check_domain("example.com.evil.net", &blocked).blocked);
        assert!(!check_domain("", &blocked).blocked);
    }

    #[test]
    fn blocked_list_is_normalized_before_matching() {
        let blocked = words(&[" WWW.Example.COM "]);
        let decision = check_domain("https://www.example.com/x", &blocked);
        assert!(decision.blocked);
        assert_eq!(decision.matched_domain.as_deref(), Some("example.com"));
        assert_eq!(decision.host, "example.com");
    }

    #[test]
    fn a_matched_domain_carries_its_category() {
        let blocked = words(&["example.com"]);
        let categories = HashMap::from([("example.com".to_string(), "adult".to_string())]);
        let matcher = DomainMatcher::with_categories(&blocked, &categories);
        let decision = matcher.check_domain("https://m.example.com/x");
        assert_eq!(decision.category.as_deref(), Some("adult"));
        assert_eq!(matcher.check_domain("other.test").category, None);
    }

    #[test]
    fn empty_blocked_domain_never_matches() {
        assert!(!check_domain("example.com", &words(&["", "  "])).blocked);
    }

    /// Benchmark manual: `cargo test --release -p opg-core matcher_scales_to_200k -- --ignored --nocapture`
    #[test]
    #[ignore = "benchmark manual"]
    fn matcher_scales_to_200k_entries() {
        let blocked: Vec<String> = (0..200_000)
            .map(|i| format!("site{i}.example.com"))
            .collect();

        let started = std::time::Instant::now();
        let matcher = DomainMatcher::new(&blocked);
        let build = started.elapsed();

        let host = "deep.sub.site199999.example.com";
        let lookups = 10_000;
        let started = std::time::Instant::now();
        for _ in 0..lookups {
            assert!(matcher.matches(host).is_some());
        }
        let lookup = started.elapsed();

        let table_bytes = matcher.domains.capacity() * std::mem::size_of::<String>();
        let string_bytes: usize = matcher.domains.iter().map(String::capacity).sum();
        println!(
            "entries={} build={build:?} {lookups}_lookup={lookup:?} per_lookup={:?} table_bytes={table_bytes} string_bytes={string_bytes} estimated_total={}",
            matcher.domains.len(),
            lookup / lookups,
            table_bytes + string_bytes
        );
    }
}
