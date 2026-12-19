//! Normalisasi nama domain dan pencocokan daftar blokir.

use crate::policy::matcher::check_domain;
use crate::webfilter::model::MAX_DOMAIN;

/// Nama domain bersih: tanpa skema, path, spasi, port, titik akhir; huruf kecil.
///
/// Mengembalikan `None` untuk alamat IP literal, nama kosong, atau karakter yang
/// bukan bagian nama host. Riwayat dan filter sama-sama melewati fungsi ini.
pub fn normalize_domain(raw: &str) -> Option<String> {
    let text = raw.trim();
    let text = text.split_once("://").map(|(_, rest)| rest).unwrap_or(text);
    let text = text.split(['/', '?', '#']).next().unwrap_or("");
    let text = text.rsplit_once('@').map(|(_, host)| host).unwrap_or(text);
    // Drop a numeric port, but never treat an IPv6 literal as host:port.
    let text = text
        .rsplit_once(':')
        .filter(|(_, port)| !port.is_empty() && port.chars().all(|c| c.is_ascii_digit()))
        .map(|(host, _)| host)
        .unwrap_or(text);
    let host = text.trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty() || host.chars().count() > MAX_DOMAIN {
        return None;
    }
    if !host
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
    {
        return None;
    }
    // An IP literal has no domain name to match or record.
    if host.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return None;
    }
    Some(host)
}

/// True bila domain ada di daftar blokir, termasuk sebagai subdomain.
pub fn is_blocked(domain: &str, blocked: &[String]) -> bool {
    check_domain(domain, blocked).blocked
}

/// Keputusan penyaringan yang gagal tertutup: tanpa daftar filter sama sekali,
/// semua akses web diblokir (FR-015).
pub fn should_block(domain: &str, blocked: &[String], list_available: bool) -> bool {
    !list_available || is_blocked(domain, blocked)
}

/// Versi UniFFI: true bila domain (setelah normalisasi) diblokir.
#[uniffi::export]
pub fn domain_blocked(domain: String, blocked: Vec<String>) -> bool {
    match normalize_domain(&domain) {
        Some(host) => is_blocked(&host, &blocked),
        None => false,
    }
}

/// Versi UniFFI: nama host ternormalisasi, atau None.
#[uniffi::export]
pub fn normalize_host(raw: String) -> Option<String> {
    normalize_domain(&raw)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tanpa_daftar_semua_diblokir() {
        let blocked = vec!["porno.example".to_string()];
        assert!(should_block("porno.example", &blocked, true));
        assert!(should_block("sub.porno.example", &blocked, true));
        assert!(!should_block("sekolah.example", &blocked, true));
        // Tanpa daftar sama sekali: gagal tertutup untuk semua domain.
        assert!(should_block("sekolah.example", &blocked, false));
        assert!(should_block("sekolah.example", &[], false));
    }

    #[test]
    fn normalizes_urls_and_case() {
        assert_eq!(normalize_domain("Example.COM."), Some("example.com".into()));
        assert_eq!(
            normalize_domain("https://user@www.Example.com:443/a?b=1"),
            Some("www.example.com".into())
        );
        assert_eq!(
            normalize_domain("  contoh.com  "),
            Some("contoh.com".into())
        );
    }

    #[test]
    fn rejects_ip_literals_and_junk() {
        assert_eq!(normalize_domain("192.168.1.1"), None);
        assert_eq!(normalize_domain(""), None);
        assert_eq!(normalize_domain("exa mple.com"), None);
        assert_eq!(
            normalize_domain("contoh.com/path with space"),
            Some("contoh.com".into())
        );
        assert_eq!(normalize_domain(&"a".repeat(MAX_DOMAIN + 1)), None);
    }

    #[test]
    fn blocks_the_domain_and_subdomains_only() {
        let blocked = vec!["example.com".to_string()];
        assert!(is_blocked("example.com", &blocked));
        assert!(is_blocked("m.example.com", &blocked));
        assert!(!is_blocked("notexample.com", &blocked));
        assert!(!is_blocked("example.com.evil.net", &blocked));
        assert!(!is_blocked("", &blocked));
    }

    #[test]
    fn uniffi_wrappers_normalize_first() {
        let blocked = vec!["example.com".to_string()];
        assert!(domain_blocked(
            "https://www.example.com/x".into(),
            blocked.clone()
        ));
        assert!(!domain_blocked("192.168.1.1".into(), blocked));
        assert_eq!(
            normalize_host("Example.com.".into()),
            Some("example.com".into())
        );
    }
}
