//! Impor subset daftar filter domain dan penyimpanan langganan.
//!
//! Parser, batas, dan kompilasi domain efektif ditambahkan pada task berikutnya.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Versi skema berkas `filter-<id>.json`.
pub const SCHEMA_VERSION: u32 = 1;

/// Satu berkas filter yang diimpor pengguna.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FilterSubscription {
    pub id: String,
    pub version: u32,
    pub name: String,
    pub source_label: String,
    pub imported_at_ms: u64,
    pub hash: String,
    pub enabled: bool,
    /// Label kategori untuk halaman blokir. Berkas lama menjadi "filter".
    #[serde(default)]
    pub category: String,
    pub blocked: Vec<String>,
    pub report: ImportReport,
}

/// Ringkasan satu impor.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportReport {
    pub total_lines: u32,
    pub accepted_block: u32,
    pub skipped: SkippedCounts,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub samples: Vec<ImportSample>,
}

/// Jumlah baris yang dilewati per alasan.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkippedCounts {
    #[serde(default, skip_serializing_if = "is_zero")]
    pub exception: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub cosmetic: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub regex: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub wildcard: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub options: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub path: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub ip_rule: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub invalid_domain: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub too_long: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub other: u32,
}

impl SkippedCounts {
    /// Catat satu baris yang dilewati ke penghitung alasannya.
    pub fn record(&mut self, reason: SkipReason) {
        let counter = match reason {
            SkipReason::Exception => &mut self.exception,
            SkipReason::Cosmetic => &mut self.cosmetic,
            SkipReason::Regex => &mut self.regex,
            SkipReason::Wildcard => &mut self.wildcard,
            SkipReason::Options => &mut self.options,
            SkipReason::Path => &mut self.path,
            SkipReason::IpRule => &mut self.ip_rule,
            SkipReason::InvalidDomain => &mut self.invalid_domain,
            SkipReason::TooLong => &mut self.too_long,
            SkipReason::Other => &mut self.other,
        };
        *counter = counter.saturating_add(1);
    }
}

/// Contoh baris yang dilewati, maksimal 20 per laporan.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportSample {
    pub line: u32,
    pub reason: String,
    pub excerpt: String,
}

/// Kesalahan impor atau penyimpanan langganan.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum FilterListError {
    #[error("berkas filter melebihi 8 MiB")]
    TooLarge,
    #[error("baris filter melebihi 4.096 karakter")]
    LineTooLong,
    #[error("jumlah domain blokir melebihi batas")]
    TooManyDomains,
    #[error("jumlah langganan melebihi batas")]
    TooManySubscriptions,
    #[error("versi langganan tidak dikenal")]
    InvalidVersion,
    #[error("berkas filter bukan UTF-8 valid")]
    InvalidEncoding,
    #[error("tanda tangan berkas filter tidak valid")]
    BadSignature,
}

fn is_zero(value: &u32) -> bool {
    *value == 0
}

/// Panjang maksimum satu baris, dalam karakter.
pub const MAX_LINE_CHARS: usize = 4_096;

/// Ukuran maksimum satu berkas filter.
pub const MAX_FILE_BYTES: usize = 8 * 1024 * 1024;

/// Domain blokir maksimum per langganan.
pub const MAX_DOMAINS_PER_SUBSCRIPTION: usize = 250_000;

/// Contoh baris maksimum per laporan.
pub const MAX_SAMPLES: usize = 20;

/// Langganan filter maksimum.
pub const MAX_SUBSCRIPTIONS: usize = 8;

/// Domain efektif maksimum setelah gabungan.
pub const MAX_EFFECTIVE_DOMAINS: usize = 300_000;

/// Alasan baris tidak dipakai.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkipReason {
    Exception,
    Cosmetic,
    Regex,
    Wildcard,
    Options,
    Path,
    IpRule,
    InvalidDomain,
    TooLong,
    Other,
}

impl SkipReason {
    /// Nama alasan yang dipakai di laporan.
    pub fn as_str(self) -> &'static str {
        match self {
            SkipReason::Exception => "exception",
            SkipReason::Cosmetic => "cosmetic",
            SkipReason::Regex => "regex",
            SkipReason::Wildcard => "wildcard",
            SkipReason::Options => "options",
            SkipReason::Path => "path",
            SkipReason::IpRule => "ip_rule",
            SkipReason::InvalidDomain => "invalid_domain",
            SkipReason::TooLong => "too_long",
            SkipReason::Other => "other",
        }
    }
}

/// Hasil parsing satu baris berkas filter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LineOutcome {
    Block(String),
    Skip(SkipReason),
    Comment,
}

/// Parse satu baris subset filter domain.
///
/// BOM dibuang, spasi dan CRLF diabaikan. Bentuk yang tidak didukung
/// dikembalikan dengan alasannya, bukan dibuang diam-diam.
pub fn parse_line(raw: &str) -> LineOutcome {
    let line = raw.trim_start_matches('\u{feff}').trim();
    if line.is_empty() || line.starts_with('!') || line.starts_with('#') {
        return LineOutcome::Comment;
    }
    if line.chars().count() > MAX_LINE_CHARS {
        return LineOutcome::Skip(SkipReason::TooLong);
    }
    if line.starts_with("@@") {
        return LineOutcome::Skip(SkipReason::Exception);
    }
    if ["##", "#@#", "#$#", "#%#"]
        .iter()
        .any(|marker| line.contains(marker))
    {
        return LineOutcome::Skip(SkipReason::Cosmetic);
    }
    if line.starts_with('/') {
        return LineOutcome::Skip(SkipReason::Regex);
    }
    if line.contains('*') {
        return LineOutcome::Skip(SkipReason::Wildcard);
    }
    if line.contains('$') {
        return LineOutcome::Skip(SkipReason::Options);
    }

    let candidate = if let Some(rest) = line.strip_prefix("||") {
        let Some(domain) = rest.strip_suffix('^') else {
            return LineOutcome::Skip(SkipReason::Other);
        };
        domain
    } else if let Some(domain) = hosts_domain(line) {
        domain
    } else {
        line
    };

    if candidate.contains('/') {
        return LineOutcome::Skip(SkipReason::Path);
    }
    if candidate.parse::<std::net::IpAddr>().is_ok() {
        return LineOutcome::Skip(SkipReason::IpRule);
    }
    // normalize_domain memotong ?#@ dan port; tolak di sini agar tidak diam-diam.
    if candidate.contains(['#', '?', '@', ':']) {
        return LineOutcome::Skip(SkipReason::Other);
    }

    match crate::webfilter::domain::normalize_domain(candidate) {
        Some(domain) => LineOutcome::Block(domain),
        None => LineOutcome::Skip(SkipReason::InvalidDomain),
    }
}

/// Domain dari baris hosts (`0.0.0.0`, `127.0.0.1`, `::`), tanpa komentar inline.
fn hosts_domain(line: &str) -> Option<&str> {
    let first = line.split_whitespace().next()?;
    if !matches!(first, "0.0.0.0" | "127.0.0.1" | "::") {
        return None;
    }
    let rest = line[first.len()..].trim_start();
    let domain = rest.split('#').next().unwrap_or_default().trim();
    (!domain.is_empty()).then_some(domain)
}

/// Hasil parsing satu berkas filter sebelum disimpan.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ParsedFilter {
    /// Domain unik dalam urutan kemunculan pertama.
    pub blocked: Vec<String>,
    pub report: ImportReport,
}

/// Umur maksimum daftar filter sebelum dianggap basi.
pub const MAX_LIST_AGE_MS: u64 = 7 * 24 * 60 * 60 * 1000;

/// Daftar filter basi. Daftar basi tetap dipakai, tetapi orang tua diberi tahu.
pub fn is_stale(imported_at_ms: u64, now_ms: u64, max_age_ms: u64) -> bool {
    now_ms.saturating_sub(imported_at_ms) > max_age_ms
}

/// Verifikasi tanda tangan lalu parse berkas filter. Tanpa tanda tangan sah,
/// tidak ada domain yang diterima.
pub fn parse_signed_filter(
    input: &[u8],
    public_key: &[u8],
    signature: &[u8],
) -> Result<ParsedFilter, FilterListError> {
    crate::crypto::verify_signature(public_key.to_vec(), input.to_vec(), signature.to_vec())
        .map_err(|_| FilterListError::BadSignature)?;
    parse_filter(input)
}

/// Parse seluruh berkas filter dan tegakkan batas ukuran serta jumlah domain.
///
/// Baris yang tidak didukung dihitung dan dicontohkan di laporan. Berkas yang
/// melewati batas ditolak penuh, tanpa hasil sebagian.
pub fn parse_filter(input: &[u8]) -> Result<ParsedFilter, FilterListError> {
    if input.len() > MAX_FILE_BYTES {
        return Err(FilterListError::TooLarge);
    }
    let text = std::str::from_utf8(input).map_err(|_| FilterListError::InvalidEncoding)?;

    let mut parsed = ParsedFilter::default();
    let mut seen = HashSet::new();
    for (index, raw) in text.lines().enumerate() {
        match parse_line(raw) {
            LineOutcome::Comment => {}
            LineOutcome::Block(domain) => {
                parsed.report.total_lines = parsed.report.total_lines.saturating_add(1);
                parsed.report.accepted_block = parsed.report.accepted_block.saturating_add(1);
                if seen.insert(domain.clone()) {
                    parsed.blocked.push(domain);
                }
            }
            LineOutcome::Skip(reason) => {
                parsed.report.total_lines = parsed.report.total_lines.saturating_add(1);
                parsed.report.skipped.record(reason);
                if parsed.report.samples.len() < MAX_SAMPLES {
                    parsed.report.samples.push(ImportSample {
                        line: u32::try_from(index + 1).unwrap_or(u32::MAX),
                        reason: reason.as_str().to_string(),
                        excerpt: sample_text(raw),
                    });
                }
            }
        }
    }
    check_domain_count(parsed.blocked.len())?;
    Ok(parsed)
}

/// Potong contoh baris agar laporan tidak membawa seluruh berkas.
fn sample_text(raw: &str) -> String {
    const MAX_SAMPLE_CHARS: usize = 200;
    let mut text: String = raw.chars().take(MAX_SAMPLE_CHARS).collect();
    if text.len() < raw.len() {
        text.push('…');
    }
    text
}

/// Hash isi berkas dengan format yang dipakai kontrak: `sha256:<hex>`.
pub fn content_hash(input: &[u8]) -> String {
    let digest = Sha256::digest(input);
    let mut hash = String::with_capacity("sha256:".len() + digest.len() * 2);
    hash.push_str("sha256:");
    for byte in digest {
        use std::fmt::Write;
        let _ = write!(hash, "{byte:02x}");
    }
    hash
}

/// Langganan yang sudah memakai hash ini, bila ada.
pub fn find_by_hash<'a>(
    subscriptions: &'a [FilterSubscription],
    hash: &str,
) -> Option<&'a FilterSubscription> {
    subscriptions
        .iter()
        .find(|subscription| subscription.hash == hash)
}

/// Tolak daftar yang melewati batas domain per langganan.
fn check_domain_count(count: usize) -> Result<(), FilterListError> {
    if count > MAX_DOMAINS_PER_SUBSCRIPTION {
        return Err(FilterListError::TooManyDomains);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_subscription() -> FilterSubscription {
        FilterSubscription {
            id: "flt_01".into(),
            version: SCHEMA_VERSION,
            name: "Daftar keluarga".into(),
            source_label: "berkas lokal".into(),
            imported_at_ms: 1_765_000_000_000,
            hash: "sha256:abc".into(),
            enabled: true,
            category: "ads".into(),
            blocked: vec!["ads.example.com".into()],
            report: ImportReport {
                total_lines: 2,
                accepted_block: 1,
                skipped: SkippedCounts {
                    exception: 1,
                    ..SkippedCounts::default()
                },
                samples: vec![ImportSample {
                    line: 2,
                    reason: "exception".into(),
                    excerpt: "@@||example.com^".into(),
                }],
            },
        }
    }

    #[test]
    fn subscription_round_trips_through_json() {
        let original = sample_subscription();
        let json = serde_json::to_string(&original).expect("serialize");
        let parsed: FilterSubscription = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(parsed, original);
    }

    #[test]
    fn accepted_forms_block_the_same_domain() {
        for line in [
            "||example.com^",
            "0.0.0.0 example.com",
            "127.0.0.1 example.com",
            ":: example.com",
            "example.com",
            "  EXAMPLE.com.  ",
            "\u{feff}||example.com^\r\n",
            "127.0.0.1 example.com # tracker",
        ] {
            assert_eq!(
                parse_line(line),
                LineOutcome::Block("example.com".into()),
                "{line:?}"
            );
        }
    }

    #[test]
    fn comments_and_empty_lines_are_ignored() {
        for line in ["", "   ", "\r\n", "! komentar", "# komentar", "\u{feff}! x"] {
            assert_eq!(parse_line(line), LineOutcome::Comment, "{line:?}");
        }
    }

    #[test]
    fn unsupported_forms_report_a_reason() {
        for (line, reason) in [
            ("@@||example.com^", SkipReason::Exception),
            ("example.com##.ad", SkipReason::Cosmetic),
            (r"/^ads\./", SkipReason::Regex),
            ("||*.example.com^", SkipReason::Wildcard),
            ("||ads.com^$third-party", SkipReason::Options),
            ("||example.com/ads^", SkipReason::Path),
            ("||192.0.2.1^", SkipReason::IpRule),
            ("192.0.2.1", SkipReason::IpRule),
            ("||exa mple.com^", SkipReason::InvalidDomain),
            ("||éxample.com^", SkipReason::InvalidDomain),
            ("example.com?x", SkipReason::Other),
            ("0.0.0.0", SkipReason::IpRule),
            ("||example.com", SkipReason::Other),
        ] {
            assert_eq!(parse_line(line), LineOutcome::Skip(reason), "{line:?}");
        }
    }

    #[test]
    fn every_skip_reason_lands_in_its_counter() {
        type Counter = fn(&SkippedCounts) -> u32;
        let cases: [(SkipReason, Counter); 10] = [
            (SkipReason::Exception, |c| c.exception),
            (SkipReason::Cosmetic, |c| c.cosmetic),
            (SkipReason::Regex, |c| c.regex),
            (SkipReason::Wildcard, |c| c.wildcard),
            (SkipReason::Options, |c| c.options),
            (SkipReason::Path, |c| c.path),
            (SkipReason::IpRule, |c| c.ip_rule),
            (SkipReason::InvalidDomain, |c| c.invalid_domain),
            (SkipReason::TooLong, |c| c.too_long),
            (SkipReason::Other, |c| c.other),
        ];
        for (reason, field) in cases {
            let mut counts = SkippedCounts::default();
            counts.record(reason);
            assert_eq!(field(&counts), 1, "{reason:?}");
        }
    }

    #[test]
    fn mixed_fixture_counts_every_reason() {
        let mut input = String::from(
            "! komentar\n@@||a.com^\na.com##.ad\n/^x/\n||*.a.com^\n||a.com^$x\n||a.com/p^\n||192.0.2.1^\n||é.com^\n||a.com\n||example.com^\n",
        );
        input.push_str(&"a".repeat(MAX_LINE_CHARS + 1));
        input.push('\n');
        let parsed = parse_filter(input.as_bytes()).expect("parse");
        let skipped = &parsed.report.skipped;
        assert_eq!(parsed.blocked, ["example.com"]);
        assert_eq!(parsed.report.accepted_block, 1);
        assert_eq!(parsed.report.total_lines, 11);
        assert_eq!(skipped.exception, 1);
        assert_eq!(skipped.cosmetic, 1);
        assert_eq!(skipped.regex, 1);
        assert_eq!(skipped.wildcard, 1);
        assert_eq!(skipped.options, 1);
        assert_eq!(skipped.path, 1);
        assert_eq!(skipped.ip_rule, 1);
        assert_eq!(skipped.invalid_domain, 1);
        assert_eq!(skipped.too_long, 1);
        assert_eq!(skipped.other, 1);
    }

    #[test]
    fn line_limit_is_checked_in_characters() {
        assert_eq!(
            parse_line(&"a".repeat(MAX_LINE_CHARS + 1)),
            LineOutcome::Skip(SkipReason::TooLong)
        );
        assert_eq!(
            parse_line(&"a".repeat(MAX_LINE_CHARS)),
            LineOutcome::Skip(SkipReason::InvalidDomain)
        );
        assert_eq!(
            parse_line(&format!("! {}", "a".repeat(MAX_LINE_CHARS))),
            LineOutcome::Comment
        );
    }

    #[test]
    fn parses_a_file_and_accounts_for_every_line() {
        let input = b"! komentar\n||example.com^\n0.0.0.0 example.com\n@@||allow.com^\n||ads.com^$third-party\nexample.org\n";
        let parsed = parse_filter(input).expect("parse");
        assert_eq!(parsed.blocked, ["example.com", "example.org"]);
        assert_eq!(parsed.report.total_lines, 5);
        assert_eq!(parsed.report.accepted_block, 3);
        assert_eq!(parsed.report.skipped.exception, 1);
        assert_eq!(parsed.report.skipped.options, 1);
        let skipped = parsed.report.skipped.exception
            + parsed.report.skipped.cosmetic
            + parsed.report.skipped.regex
            + parsed.report.skipped.wildcard
            + parsed.report.skipped.options
            + parsed.report.skipped.path
            + parsed.report.skipped.ip_rule
            + parsed.report.skipped.invalid_domain
            + parsed.report.skipped.too_long
            + parsed.report.skipped.other;
        assert_eq!(
            parsed.report.total_lines,
            parsed.report.accepted_block + skipped
        );
        assert_eq!(parsed.report.samples.len(), 2);
        assert_eq!(parsed.report.samples[0].line, 4);
        assert_eq!(parsed.report.samples[0].reason, "exception");
    }

    #[test]
    fn duplicate_domains_are_stored_once_but_every_line_counts() {
        let parsed = parse_filter(b"example.com\n||example.com^\n").expect("parse");
        assert_eq!(parsed.blocked, ["example.com"]);
        assert_eq!(parsed.report.accepted_block, 2);
    }

    #[test]
    fn samples_are_capped_and_shortened() {
        let mut input = String::new();
        for _ in 0..25 {
            input.push_str("@@||example.com^\n");
        }
        input.push_str(&format!("{}\n", "a".repeat(300)));
        let parsed = parse_filter(input.as_bytes()).expect("parse");
        assert_eq!(parsed.report.skipped.exception, 25);
        assert_eq!(parsed.report.samples.len(), MAX_SAMPLES);
        assert!(parsed.report.samples[0].excerpt.chars().count() <= 201);
    }

    #[test]
    fn file_limits_are_enforced() {
        assert!(matches!(
            parse_filter(&vec![b'a'; MAX_FILE_BYTES + 1]),
            Err(FilterListError::TooLarge)
        ));
        let at_limit = parse_filter(&vec![b'a'; MAX_FILE_BYTES]).expect("batas tepat diterima");
        assert_eq!(at_limit.report.skipped.too_long, 1);
        assert!(matches!(
            parse_filter(&[0xff]),
            Err(FilterListError::InvalidEncoding)
        ));
    }

    #[test]
    fn domain_count_boundary() {
        assert_eq!(check_domain_count(MAX_DOMAINS_PER_SUBSCRIPTION), Ok(()));
        assert_eq!(
            check_domain_count(MAX_DOMAINS_PER_SUBSCRIPTION + 1),
            Err(FilterListError::TooManyDomains)
        );
    }

    #[test]
    fn content_hash_is_stable_and_prefixed() {
        let hash = content_hash(b"example.com\n");
        assert_eq!(hash, content_hash(b"example.com\n"));
        assert!(hash.starts_with("sha256:"));
        assert_eq!(hash.len(), "sha256:".len() + 64);
        assert_ne!(hash, content_hash(b"example.org\n"));
    }

    #[test]
    fn duplicate_hash_finds_the_existing_subscription() {
        let subscription = FilterSubscription {
            hash: content_hash(b"x"),
            ..sample_subscription()
        };
        let found = find_by_hash(std::slice::from_ref(&subscription), &subscription.hash);
        assert_eq!(found.map(|s| s.id.as_str()), Some(subscription.id.as_str()));
        assert!(find_by_hash(&[subscription], &content_hash(b"y")).is_none());
    }

    /// Benchmark manual: `cargo test --release -p opg-core imports_206k_adguard_rules -- --ignored --nocapture`
    #[test]
    #[ignore = "benchmark manual"]
    fn imports_206k_adguard_rules() {
        let input: String = (0..206_000)
            .map(|i| format!("||ads{i}.example.com^\n"))
            .collect();
        let started = std::time::Instant::now();
        let parsed = parse_filter(input.as_bytes()).expect("parse");
        let parse_time = started.elapsed();

        let started = std::time::Instant::now();
        let matcher = crate::policy::matcher::DomainMatcher::new(&parsed.blocked);
        let build_time = started.elapsed();

        let lookups = 10_000;
        let started = std::time::Instant::now();
        for domain in parsed.blocked.iter().take(lookups) {
            assert!(matcher.matches(domain).is_some());
        }
        let lookup_time = started.elapsed();

        let payload = serde_json::to_string(&parsed.blocked)
            .expect("payload")
            .len();
        println!(
            "rules={} bytes_in={} parse={parse_time:?} matcher_build={build_time:?} {lookups}_lookup={lookup_time:?} per_lookup={:?} payload_bytes={payload}",
            parsed.blocked.len(),
            input.len(),
            lookup_time / lookups as u32
        );
    }

    #[test]
    fn zero_counts_and_empty_samples_are_omitted() {
        let report = ImportReport::default();
        let json = serde_json::to_string(&report).expect("serialize");
        assert!(!json.contains("samples"), "{json}");
        assert!(!json.contains("exception"), "{json}");
    }
}
