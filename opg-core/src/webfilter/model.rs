//!
//! Bentuk JSON mengikuti `specs/005-web-filter-domain-history/data-model.md`.

use serde::{Deserialize, Serialize};

/// Panjang maksimum nama domain menurut DNS.
pub const MAX_DOMAIN: usize = 253;

/// Kategori daftar filter. Kategori ditentukan oleh sumber daftar, bukan oleh URL.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum FilterCategory {
    Adult,
    Ads,
    Malware,
    Tracking,
    Other,
}

impl FilterCategory {
    pub const ALL: [FilterCategory; 5] = [
        FilterCategory::Adult,
        FilterCategory::Ads,
        FilterCategory::Malware,
        FilterCategory::Tracking,
        FilterCategory::Other,
    ];

    /// Kategori yang diblokir pada profil perlindungan bawaan.
    pub const DEFAULT_BLOCKED: [FilterCategory; 3] = [
        FilterCategory::Adult,
        FilterCategory::Ads,
        FilterCategory::Malware,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            FilterCategory::Adult => "adult",
            FilterCategory::Ads => "ads",
            FilterCategory::Malware => "malware",
            FilterCategory::Tracking => "tracking",
            FilterCategory::Other => "other",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|category| category.as_str() == value)
    }

    pub fn blocked_by_default(self) -> bool {
        Self::DEFAULT_BLOCKED.contains(&self)
    }
}

/// Satu agregat kunjungan domain dari perangkat anak.
#[derive(uniffi::Record, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct WebVisit {
    pub domain: String,
    pub count: u32,
    pub time_ms: u64,
}

impl WebVisit {
    /// Domain tidak kosong dan muat batas DNS; hitungan minimal satu.
    pub fn validate(&self) -> Result<(), WebFilterError> {
        if self.domain.trim().is_empty()
            || self.domain.chars().count() > MAX_DOMAIN
            || self.count == 0
        {
            return Err(WebFilterError::InvalidVisit);
        }
        Ok(())
    }
}

/// Status filter web yang dilaporkan di /status.
#[derive(uniffi::Enum, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum WebStatus {
    Active,
    ConsentRevoked,
    PausedOtherVpn,
    Off,
}

impl WebStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::ConsentRevoked => "consent_revoked",
            Self::PausedOtherVpn => "paused_other_vpn",
            Self::Off => "off",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "active" => Some(Self::Active),
            "consent_revoked" => Some(Self::ConsentRevoked),
            "paused_other_vpn" => Some(Self::PausedOtherVpn),
            "off" => Some(Self::Off),
            _ => None,
        }
    }
}

/// Kesalahan data filter web.
#[derive(Debug, thiserror::Error, uniffi::Error, PartialEq, Eq)]
pub enum WebFilterError {
    #[error("invalid domain")]
    InvalidDomain,
    #[error("invalid visit")]
    InvalidVisit,
    #[error("invalid dns packet")]
    InvalidDns,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kategori_roundtrip_dan_bawaan() {
        for category in FilterCategory::ALL {
            assert_eq!(FilterCategory::parse(category.as_str()), Some(category));
        }
        assert_eq!(FilterCategory::parse("lain"), None);
        assert!(FilterCategory::Adult.blocked_by_default());
        assert!(FilterCategory::Ads.blocked_by_default());
        assert!(FilterCategory::Malware.blocked_by_default());
        assert!(!FilterCategory::Tracking.blocked_by_default());
        assert!(!FilterCategory::Other.blocked_by_default());
    }

    #[test]
    fn visit_needs_domain_and_count() {
        let ok = WebVisit {
            domain: "contoh.com".into(),
            count: 1,
            time_ms: 5,
        };
        assert_eq!(ok.validate(), Ok(()));
        assert_eq!(
            WebVisit {
                domain: " ".into(),
                ..ok.clone()
            }
            .validate(),
            Err(WebFilterError::InvalidVisit)
        );
        assert_eq!(
            WebVisit { count: 0, ..ok }.validate(),
            Err(WebFilterError::InvalidVisit)
        );
    }

    #[test]
    fn status_strings_round_trip() {
        for status in [
            WebStatus::Active,
            WebStatus::ConsentRevoked,
            WebStatus::PausedOtherVpn,
            WebStatus::Off,
        ] {
            assert_eq!(WebStatus::parse(status.as_str()), Some(status));
        }
        assert_eq!(WebStatus::parse("unknown"), None);
    }
}
