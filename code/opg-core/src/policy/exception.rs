//! Pengecualian sementara yang diberikan orang tua untuk satu aplikasi.
//!
//! Pengecualian hanya melewati batas waktu dan jadwal, bukan paket yang
//! diblokir total. Pengecualian disimpan pemanggil (storage) dan divalidasi di sini.

use super::model::PolicyError;

/// Batas terpanjang satu pengecualian.
pub const MAX_EXCEPTION_MS: u64 = 60 * 60 * 1000;

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct TemporaryException {
    pub package: String,
    pub granted_at_ms: u64,
    pub expires_at_ms: u64,
}

impl TemporaryException {
    /// Beri pengecualian. Durasi 0 atau melebihi batas ditolak.
    pub fn grant(package: &str, now_ms: u64, duration_ms: u64) -> Result<Self, PolicyError> {
        if package.is_empty() || duration_ms == 0 || duration_ms > MAX_EXCEPTION_MS {
            return Err(PolicyError::InvalidException);
        }
        Ok(Self {
            package: package.to_string(),
            granted_at_ms: now_ms,
            expires_at_ms: now_ms.saturating_add(duration_ms),
        })
    }

    /// Aktif hanya dalam jendela [diberikan, kedaluwarsa).
    pub fn is_active(&self, now_ms: u64) -> bool {
        now_ms >= self.granted_at_ms && now_ms < self.expires_at_ms
    }

    /// Validasi saat dibaca dari penyimpanan atau wire.
    pub fn validate(&self) -> Result<(), PolicyError> {
        let duration = self.expires_at_ms.saturating_sub(self.granted_at_ms);
        if self.package.is_empty() || duration == 0 || duration > MAX_EXCEPTION_MS {
            return Err(PolicyError::InvalidException);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pengecualian_aktif_dalam_jendela() {
        let e = TemporaryException::grant("com.contoh", 1_000, 30 * 60 * 1000).unwrap();
        assert!(!e.is_active(999));
        assert!(e.is_active(1_000));
        assert!(e.is_active(1_000 + 30 * 60 * 1000 - 1));
        assert!(!e.is_active(1_000 + 30 * 60 * 1000));
    }

    #[test]
    fn durasi_tidak_valid_ditolak() {
        assert_eq!(
            TemporaryException::grant("com.contoh", 0, 0),
            Err(PolicyError::InvalidException)
        );
        assert_eq!(
            TemporaryException::grant("com.contoh", 0, MAX_EXCEPTION_MS + 1),
            Err(PolicyError::InvalidException)
        );
        assert_eq!(
            TemporaryException::grant("", 0, 1_000),
            Err(PolicyError::InvalidException)
        );
    }

    #[test]
    fn jam_mundur_tidak_memperpanjang_pengecualian() {
        let e = TemporaryException::grant("com.contoh", 10_000, 1_000).unwrap();
        assert_eq!(e.expires_at_ms, 11_000);
        assert!(!e.is_active(5_000));
    }
}
