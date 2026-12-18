//! Kredensial orang tua dan kode pemulihan.
//!
//! Kredensial disimpan sebagai hash Argon2id bergaram, bukan teks asli. Kode
//! pemulihan hanya ditampilkan sekali saat dibuat, lalu dipakai sekali.

use argon2::Argon2;
use rand::rngs::OsRng;
use rand::RngCore;
use zeroize::Zeroize;

const SALT_LEN: usize = 16;
const HASH_LEN: usize = 32;
pub const MIN_CREDENTIAL_LEN: usize = 6;
pub const RECOVERY_CODE_GROUPS: usize = 4;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum GuardianError {
    #[error("kredensial terlalu pendek")]
    WeakCredential,
    #[error("kredensial salah")]
    BadCredential,
    #[error("kode pemulihan sudah dipakai")]
    RecoveryUsed,
    #[error("hash gagal")]
    HashFailed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuardianCredential {
    salt: [u8; SALT_LEN],
    hash: [u8; HASH_LEN],
}

fn derive(secret: &[u8], salt: &[u8]) -> Result<[u8; HASH_LEN], GuardianError> {
    let mut out = [0u8; HASH_LEN];
    Argon2::default()
        .hash_password_into(secret, salt, &mut out)
        .map_err(|_| GuardianError::HashFailed)?;
    Ok(out)
}

/// Bandingkan dua hash tanpa keluar lebih awal.
fn equal(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

impl GuardianCredential {
    pub fn create(secret: &str) -> Result<Self, GuardianError> {
        if secret.chars().count() < MIN_CREDENTIAL_LEN {
            return Err(GuardianError::WeakCredential);
        }
        let mut salt = [0u8; SALT_LEN];
        OsRng.fill_bytes(&mut salt);
        let hash = derive(secret.as_bytes(), &salt)?;
        Ok(Self { salt, hash })
    }

    pub fn verify(&self, secret: &str) -> bool {
        match derive(secret.as_bytes(), &self.salt) {
            Ok(candidate) => equal(&candidate, &self.hash),
            Err(_) => false,
        }
    }

    /// Ganti kredensial hanya dengan kredensial lama yang benar.
    pub fn change(&mut self, old: &str, new: &str) -> Result<(), GuardianError> {
        if !self.verify(old) {
            return Err(GuardianError::BadCredential);
        }
        *self = Self::create(new)?;
        Ok(())
    }
}

/// Kode pemulihan sekali pakai untuk memulihkan akses orang tua.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryCode {
    salt: [u8; SALT_LEN],
    hash: [u8; HASH_LEN],
    used: bool,
}

impl RecoveryCode {
    /// Buat kode baru. Kode teks asli dikembalikan sekali dan tidak disimpan.
    pub fn generate() -> (Self, String) {
        let mut raw = [0u8; 12];
        OsRng.fill_bytes(&mut raw);
        let code = raw
            .chunks(3)
            .map(|chunk| {
                chunk
                    .iter()
                    .map(|byte| format!("{byte:02X}"))
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("-");
        let mut salt = [0u8; SALT_LEN];
        OsRng.fill_bytes(&mut salt);
        let hash = derive(code.as_bytes(), &salt).unwrap_or([0u8; HASH_LEN]);
        (
            Self {
                salt,
                hash,
                used: false,
            },
            code,
        )
    }

    /// Pakai kode sekali. Kode salah tidak menghabiskan kode.
    pub fn redeem(&mut self, code: &str) -> Result<(), GuardianError> {
        if self.used {
            return Err(GuardianError::RecoveryUsed);
        }
        let candidate = derive(code.as_bytes(), &self.salt)?;
        if !equal(&candidate, &self.hash) {
            return Err(GuardianError::BadCredential);
        }
        self.used = true;
        Ok(())
    }
}

/// Kosongkan rahasia di memori sebelum dibuang.
pub fn wipe(secret: &mut String) {
    secret.zeroize();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kredensial_benar_diterima_salah_ditolak() {
        let cred = GuardianCredential::create("rahasia-123").unwrap();
        assert!(cred.verify("rahasia-123"));
        assert!(!cred.verify("rahasia-124"));
        assert!(!cred.verify(""));
    }

    #[test]
    fn kredensial_pendek_ditolak() {
        assert_eq!(
            GuardianCredential::create("12345"),
            Err(GuardianError::WeakCredential)
        );
    }

    #[test]
    fn ganti_kredensial_butuh_yang_lama() {
        let mut cred = GuardianCredential::create("lama-12345").unwrap();
        assert_eq!(
            cred.change("salah", "baru-12345"),
            Err(GuardianError::BadCredential)
        );
        cred.change("lama-12345", "baru-12345").unwrap();
        assert!(cred.verify("baru-12345"));
        assert!(!cred.verify("lama-12345"));
    }

    #[test]
    fn dua_kredensial_sama_punya_hash_berbeda() {
        let a = GuardianCredential::create("sama-12345").unwrap();
        let b = GuardianCredential::create("sama-12345").unwrap();
        assert_ne!(a, b);
        assert!(a.verify("sama-12345") && b.verify("sama-12345"));
    }

    #[test]
    fn kode_pemulihan_sekali_pakai() {
        let (mut recovery, code) = RecoveryCode::generate();
        assert_eq!(recovery.redeem("SALAH"), Err(GuardianError::BadCredential));
        recovery.redeem(&code).unwrap();
        assert_eq!(recovery.redeem(&code), Err(GuardianError::RecoveryUsed));
    }

    #[test]
    fn kode_pemulihan_berbeda_tiap_kali() {
        let (_, a) = RecoveryCode::generate();
        let (_, b) = RecoveryCode::generate();
        assert_ne!(a, b);
        assert_eq!(a.split('-').count(), RECOVERY_CODE_GROUPS);
    }
}
