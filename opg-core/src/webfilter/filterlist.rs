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
    fn zero_counts_and_empty_samples_are_omitted() {
        let report = ImportReport::default();
        let json = serde_json::to_string(&report).expect("serialize");
        assert!(!json.contains("samples"), "{json}");
        assert!(!json.contains("exception"), "{json}");
    }
}
