//! Skema discovery LAN (mDNS). Helper TXT di sini MURNI & teruji; wrapper mDNS
//! multicast (advertise/browse via mdns-sd) menyusul di wiring perangkat —
//! multicast tak dapat diuji andal di container, jadi divalidasi di HP/desktop.

/// Tipe layanan mDNS yang diumumkan perangkat anak.
pub const SERVICE_TYPE: &str = "_opg._tcp.local.";
/// Versi protokol discovery; perangkat dengan versi berbeda diabaikan.
pub const PROTO_VERSION: &str = "1";

const TXT_VERSION_KEY: &str = "v";
const TXT_PORT_KEY: &str = "port";

/// Record TXT yang diumumkan bersama layanan.
pub fn build_txt(port: u16) -> Vec<(String, String)> {
    vec![
        (TXT_VERSION_KEY.to_string(), PROTO_VERSION.to_string()),
        (TXT_PORT_KEY.to_string(), port.to_string()),
    ]
}

/// Validasi TXT layanan yang ditemukan. Kembalikan port HANYA bila skema cocok
/// (versi proto dikenal + port valid). Layanan lain / TXT tak lengkap → None.
pub fn parse_txt(props: &[(String, String)]) -> Option<u16> {
    let mut version: Option<&str> = None;
    let mut port: Option<u16> = None;
    for (k, val) in props {
        match k.as_str() {
            TXT_VERSION_KEY => version = Some(val.as_str()),
            TXT_PORT_KEY => port = val.parse::<u16>().ok().filter(|&p| p != 0),
            _ => {}
        }
    }
    if version == Some(PROTO_VERSION) {
        port
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn txt_valid_kembalikan_port() {
        assert_eq!(parse_txt(&build_txt(5555)), Some(5555));
    }

    #[test]
    fn versi_hilang_atau_salah_diabaikan() {
        let no_ver = vec![("port".to_string(), "5555".to_string())];
        assert_eq!(parse_txt(&no_ver), None);
        let bad_ver = vec![
            ("v".to_string(), "99".to_string()),
            ("port".to_string(), "5555".to_string()),
        ];
        assert_eq!(parse_txt(&bad_ver), None);
    }

    #[test]
    fn port_hilang_atau_rusak_diabaikan() {
        let no_port = vec![("v".to_string(), "1".to_string())];
        assert_eq!(parse_txt(&no_port), None);
        let bad_port = vec![
            ("v".to_string(), "1".to_string()),
            ("port".to_string(), "bukan-angka".to_string()),
        ];
        assert_eq!(parse_txt(&bad_port), None);
        // Port 0 tak bisa disambungi → ditolak.
        let zero_port = vec![
            ("v".to_string(), "1".to_string()),
            ("port".to_string(), "0".to_string()),
        ];
        assert_eq!(parse_txt(&zero_port), None);
    }

    #[test]
    fn layanan_lain_diabaikan() {
        // TXT dari layanan non-opg (mis. printer) tanpa kunci kita → None.
        let other = vec![("model".to_string(), "HP-123".to_string())];
        assert_eq!(parse_txt(&other), None);
    }
}
