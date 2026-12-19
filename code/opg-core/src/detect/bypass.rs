//! Deteksi sinyal bypass perlindungan: VPN lain, DNS privat, proxy,
//! browser alternatif, dan perlindungan yang dimatikan.
//!
//! Shim platform hanya mengumpulkan sinyal mentah. Keputusan jenis bypass
//! dan urutan laporannya ada di sini, supaya Android dan iOS sama.

use serde::{Deserialize, Serialize};

/// Batas jumlah browser alternatif yang dilaporkan satu sinyal.
pub const MAX_ALTERNATE_BROWSERS: usize = 8;

/// Satu jenis upaya bypass yang terdeteksi.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum BypassKind {
    Vpn,
    PrivateDns,
    Proxy,
    AlternateBrowser,
    ProtectionDisabled,
}

impl BypassKind {
    /// Kode stabil untuk laporan, log, dan dashboard.
    pub fn code(self) -> &'static str {
        match self {
            BypassKind::Vpn => "bypass_vpn",
            BypassKind::PrivateDns => "bypass_private_dns",
            BypassKind::Proxy => "bypass_proxy",
            BypassKind::AlternateBrowser => "bypass_browser",
            BypassKind::ProtectionDisabled => "bypass_protection_off",
        }
    }
}

/// Sinyal mentah dari platform. Isian teks kosong berarti tidak ada.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct BypassSignals {
    pub vpn_active: bool,
    pub private_dns: bool,
    pub proxy_configured: bool,
    /// Paket browser yang bisa membuka web tetapi tidak diizinkan orang tua.
    pub alternate_browsers: Vec<String>,
    pub protection_disabled: bool,
}

impl BypassSignals {
    /// Tidak ada sinyal sama sekali.
    pub fn clean() -> Self {
        Self {
            vpn_active: false,
            private_dns: false,
            proxy_configured: false,
            alternate_browsers: Vec::new(),
            protection_disabled: false,
        }
    }
}

/// Jenis bypass yang aktif, urut tetap dan tanpa duplikat.
///
/// Urutan tetap membuat laporan stabil antar push, sehingga dashboard bisa
/// membandingkan snapshot tanpa melihat perubahan palsu.
#[uniffi::export]
pub fn detect_bypass(signals: BypassSignals) -> Vec<BypassKind> {
    let mut kinds = Vec::with_capacity(5);
    if signals.vpn_active {
        kinds.push(BypassKind::Vpn);
    }
    if signals.private_dns {
        kinds.push(BypassKind::PrivateDns);
    }
    if signals.proxy_configured {
        kinds.push(BypassKind::Proxy);
    }
    let has_browser = signals
        .alternate_browsers
        .iter()
        .take(MAX_ALTERNATE_BROWSERS)
        .any(|package| !package.trim().is_empty());
    if has_browser {
        kinds.push(BypassKind::AlternateBrowser);
    }
    if signals.protection_disabled {
        kinds.push(BypassKind::ProtectionDisabled);
    }
    kinds
}

/// Kode stabil satu jenis bypass, untuk laporan dan dashboard.
#[uniffi::export]
pub fn bypass_code(kind: BypassKind) -> String {
    kind.code().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sinyal_bersih_tidak_menghasilkan_bypass() {
        assert!(detect_bypass(BypassSignals::clean()).is_empty());
    }

    #[test]
    fn setiap_jenis_sinyal_terdeteksi() {
        let cases = [
            (
                BypassSignals {
                    vpn_active: true,
                    ..BypassSignals::clean()
                },
                BypassKind::Vpn,
            ),
            (
                BypassSignals {
                    private_dns: true,
                    ..BypassSignals::clean()
                },
                BypassKind::PrivateDns,
            ),
            (
                BypassSignals {
                    proxy_configured: true,
                    ..BypassSignals::clean()
                },
                BypassKind::Proxy,
            ),
            (
                BypassSignals {
                    alternate_browsers: vec!["com.contoh.browser".into()],
                    ..BypassSignals::clean()
                },
                BypassKind::AlternateBrowser,
            ),
            (
                BypassSignals {
                    protection_disabled: true,
                    ..BypassSignals::clean()
                },
                BypassKind::ProtectionDisabled,
            ),
        ];
        for (signals, expected) in cases {
            assert_eq!(detect_bypass(signals), vec![expected]);
        }
    }

    #[test]
    fn urutan_tetap_dan_tanpa_duplikat() {
        let signals = BypassSignals {
            vpn_active: true,
            private_dns: true,
            proxy_configured: true,
            alternate_browsers: vec!["a".into(), "a".into(), "b".into()],
            protection_disabled: true,
        };
        assert_eq!(
            detect_bypass(signals),
            vec![
                BypassKind::Vpn,
                BypassKind::PrivateDns,
                BypassKind::Proxy,
                BypassKind::AlternateBrowser,
                BypassKind::ProtectionDisabled,
            ]
        );
    }

    #[test]
    fn browser_kosong_diabaikan() {
        let signals = BypassSignals {
            alternate_browsers: vec!["  ".into()],
            ..BypassSignals::clean()
        };
        assert!(detect_bypass(signals).is_empty());
    }

    #[test]
    fn kode_stabil() {
        assert_eq!(BypassKind::Vpn.code(), "bypass_vpn");
        assert_eq!(BypassKind::PrivateDns.code(), "bypass_private_dns");
        assert_eq!(BypassKind::Proxy.code(), "bypass_proxy");
        assert_eq!(BypassKind::AlternateBrowser.code(), "bypass_browser");
        assert_eq!(
            BypassKind::ProtectionDisabled.code(),
            "bypass_protection_off"
        );
    }
}
