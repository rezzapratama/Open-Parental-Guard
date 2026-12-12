//! Crypto E2E: setiap perangkat punya keypair X25519 statis (lahir saat pairing).
//! Seal/open memakai Diffie-Hellman statis-statis → kunci ChaCha20-Poly1305.
//! Nonce acak 12 byte ditaruh di depan ciphertext. Simetris: pengirim dan
//! penerima menurunkan kunci yang sama.

use chacha20poly1305::{
    aead::{Aead, KeyInit},
    ChaCha20Poly1305, Key, Nonce,
};
use rand::{rngs::OsRng, RngCore};
use x25519_dalek::{PublicKey, StaticSecret};

const NONCE_LEN: usize = 12;
const KEY_LEN: usize = 32;

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum CryptoError {
    #[error("panjang kunci harus 32 byte")]
    BadKeyLength,
    #[error("data tersegel rusak atau kunci salah")]
    Decrypt,
}

/// Keypair perangkat. `secret` tak pernah keluar dari perangkat di produksi;
/// diekspos di sini hanya untuk disimpan lokal terenkripsi oleh pemanggil.
#[derive(uniffi::Record, Clone)]
pub struct KeyPair {
    pub public: Vec<u8>,
    pub secret: Vec<u8>,
}

fn to_array(bytes: &[u8]) -> Result<[u8; KEY_LEN], CryptoError> {
    bytes.try_into().map_err(|_| CryptoError::BadKeyLength)
}

fn shared_key(secret: &[u8], peer_public: &[u8]) -> Result<[u8; KEY_LEN], CryptoError> {
    let secret = StaticSecret::from(to_array(secret)?);
    let peer = PublicKey::from(to_array(peer_public)?);
    Ok(secret.diffie_hellman(&peer).to_bytes())
}

#[uniffi::export]
pub fn generate_keypair() -> KeyPair {
    let secret = StaticSecret::random_from_rng(OsRng);
    let public = PublicKey::from(&secret);
    KeyPair {
        public: public.to_bytes().to_vec(),
        secret: secret.to_bytes().to_vec(),
    }
}

/// Segel `plaintext` dari pemilik `sender_secret` untuk `recipient_public`.
/// Keluaran: nonce(12) || ciphertext+tag.
#[uniffi::export]
pub fn seal(
    sender_secret: Vec<u8>,
    recipient_public: Vec<u8>,
    plaintext: Vec<u8>,
) -> Result<Vec<u8>, CryptoError> {
    let key = shared_key(&sender_secret, &recipient_public)?;
    let cipher = ChaCha20Poly1305::new(Key::from_slice(&key));
    let mut nonce = [0u8; NONCE_LEN];
    OsRng.fill_bytes(&mut nonce);
    let ct = cipher
        .encrypt(Nonce::from_slice(&nonce), plaintext.as_ref())
        .map_err(|_| CryptoError::Decrypt)?;
    let mut out = Vec::with_capacity(NONCE_LEN + ct.len());
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&ct);
    Ok(out)
}

/// Buka data tersegel di sisi penerima (`recipient_secret`) dari `sender_public`.
#[uniffi::export]
pub fn open(
    recipient_secret: Vec<u8>,
    sender_public: Vec<u8>,
    sealed: Vec<u8>,
) -> Result<Vec<u8>, CryptoError> {
    if sealed.len() < NONCE_LEN {
        return Err(CryptoError::Decrypt);
    }
    let key = shared_key(&recipient_secret, &sender_public)?;
    let cipher = ChaCha20Poly1305::new(Key::from_slice(&key));
    let (nonce, ct) = sealed.split_at(NONCE_LEN);
    cipher
        .decrypt(Nonce::from_slice(nonce), ct)
        .map_err(|_| CryptoError::Decrypt)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_antar_perangkat() {
        let anak = generate_keypair();
        let ortu = generate_keypair();
        let pesan = b"lokasi: -6.2,106.8".to_vec();

        let sealed = seal(anak.secret.clone(), ortu.public.clone(), pesan.clone()).unwrap();
        // ortu membuka dengan secret-nya + public anak
        let dibuka = open(ortu.secret.clone(), anak.public.clone(), sealed).unwrap();
        assert_eq!(dibuka, pesan);
    }

    #[test]
    fn nonce_acak_beda_tiap_seal() {
        let a = generate_keypair();
        let b = generate_keypair();
        let s1 = seal(a.secret.clone(), b.public.clone(), b"x".to_vec()).unwrap();
        let s2 = seal(a.secret.clone(), b.public.clone(), b"x".to_vec()).unwrap();
        assert_ne!(s1, s2, "nonce acak harus membuat ciphertext berbeda");
    }

    #[test]
    fn kunci_salah_gagal() {
        let anak = generate_keypair();
        let ortu = generate_keypair();
        let penyusup = generate_keypair();
        let sealed = seal(anak.secret.clone(), ortu.public.clone(), b"rahasia".to_vec()).unwrap();
        // penyusup coba buka dengan secret-nya
        let r = open(penyusup.secret.clone(), anak.public.clone(), sealed);
        assert!(matches!(r, Err(CryptoError::Decrypt)));
    }

    #[test]
    fn panjang_kunci_salah_ditolak() {
        let r = seal(vec![0u8; 10], vec![0u8; 32], b"x".to_vec());
        assert!(matches!(r, Err(CryptoError::BadKeyLength)));
    }

    #[test]
    fn sealed_terlalu_pendek_gagal() {
        let a = generate_keypair();
        let b = generate_keypair();
        let r = open(b.secret.clone(), a.public.clone(), vec![0u8; 5]);
        assert!(matches!(r, Err(CryptoError::Decrypt)));
    }
}
