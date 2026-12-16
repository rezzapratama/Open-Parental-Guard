//! Impor subset daftar filter domain dan penyimpanan langganan.
//!
//! Parser, batas, dan kompilasi domain efektif ditambahkan pada task berikutnya.

use serde::{Deserialize, Serialize};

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
    pub text: String,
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
}

fn is_zero(value: &u32) -> bool {
    *value == 0
}

/// Panjang maksimum satu baris, dalam karakter.
pub const MAX_LINE_CHARS: usize = 4_096;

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
                    text: "@@||example.com^".into(),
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
    fn zero_counts_and_empty_samples_are_omitted() {
        let report = ImportReport::default();
        let json = serde_json::to_string(&report).expect("serialize");
        assert!(!json.contains("samples"), "{json}");
        assert!(!json.contains("exception"), "{json}");
    }
}
