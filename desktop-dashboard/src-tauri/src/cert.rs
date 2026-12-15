use std::fs;
use std::path::Path;

/// Self-signed cert + key (PEM) for the LAN sync server (sec1). Generated once
/// and reused, so the fingerprint the phone pins at pairing stays valid across
/// dashboard restarts.
pub struct ServerCert {
    pub certificate: Vec<u8>,
    pub private_key: Vec<u8>,
}

/// Loads the stored cert+key, or generates and persists a fresh self-signed pair.
pub fn load_or_generate(cert_path: &Path, key_path: &Path) -> ServerCert {
    if let (Ok(certificate), Ok(private_key)) = (fs::read(cert_path), fs::read(key_path)) {
        return ServerCert {
            certificate,
            private_key,
        };
    }
    let rcgen::CertifiedKey { cert, signing_key } =
        rcgen::generate_simple_self_signed(vec!["localhost".to_string()])
            .expect("self-signed cert generation");
    let certificate = cert.pem().into_bytes();
    let private_key = signing_key.serialize_pem().into_bytes();
    // A failed write only means a new cert next start, which phones paired before then reject.
    for (path, bytes) in [(cert_path, &certificate), (key_path, &private_key)] {
        if let Err(e) = crate::persist::write_atomic(path, bytes) {
            eprintln!("could not save {}: {e}", path.display());
        }
    }
    ServerCert {
        certificate,
        private_key,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cert_is_generated_once_and_reused_across_restarts() {
        let dir = std::env::temp_dir().join(format!("opg-cert-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let (c, k) = (dir.join("sync-cert.pem"), dir.join("sync-key.pem"));

        let first = load_or_generate(&c, &k);
        assert!(
            first
                .certificate
                .starts_with(b"-----BEGIN CERTIFICATE-----")
        );
        assert!(
            std::str::from_utf8(&first.private_key)
                .unwrap()
                .contains("BEGIN PRIVATE KEY")
        );

        // A restart loads the same cert, so the phone's pinned fingerprint still matches.
        let second = load_or_generate(&c, &k);
        assert_eq!(
            first.certificate, second.certificate,
            "cert must persist across restarts"
        );
        assert_eq!(first.private_key, second.private_key);
        let _ = fs::remove_dir_all(&dir);
    }
}
