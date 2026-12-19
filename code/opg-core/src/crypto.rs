//! Crypto E2E Pagari Saja.
//!
//! Tiap perangkat punya keypair X25519 statis (lahir saat pairing). `seal`/`open`:
//! DH statis-statis → HKDF-SHA256 menurunkan DUA kunci berarah → XChaCha20-Poly1305
//! (nonce acak 192-bit) dengan AAD. Dua kunci berarah + nonce 192-bit mencegah
//! nonce-reuse antar-arah (anak→ortu vs ortu→anak).
//!
//! Keamanan — yang DIBERI dan yang TIDAK:
//! - Membuktikan pesan berasal dari pemegang kunci bersama pasangan ini — BUKAN
//!   identitas pengirim atau kesegaran per-pesan. Pengikatan identitas pengirim +
//!   counter/timestamp anti-replay diisi lewat `aad` oleh layer sesi (M1), bukan
//!   di sini; crate ini hanya mengautentikasi `aad` yang diberikan.
//! - TANPA forward secrecy: kunci statis, tak dirotasi. Satu secret bocor membuka
//!   seluruh lalu lintas lampau/depan pasangan itu. Roadmap: handshake ephemeral
//!   (Noise/X3DH + ratchet).

use chacha20poly1305::{
    aead::{Aead, KeyInit, Payload},
    Key, XChaCha20Poly1305, XNonce,
};
use ed25519_dalek::{Signature, VerifyingKey};
use hkdf::Hkdf;
use rand::{rngs::OsRng, RngCore};
use sha2::Sha256;
use x25519_dalek::{PublicKey, StaticSecret};
use zeroize::{Zeroize, Zeroizing};

const NONCE_LEN: usize = 24; // XChaCha20-Poly1305
const KEY_LEN: usize = 32;
/// Pemisah domain HKDF; ganti bila format sesi berubah tak-kompatibel.
const HKDF_INFO: &[u8] = b"opg-core/v1 e2e directional keys";

#[derive(Debug, thiserror::Error, uniffi::Error, PartialEq, Eq)]
pub enum CryptoError {
    #[error("secret lokal harus 32 byte")]
    BadLocalKey,
    #[error("public key peer harus 32 byte")]
    BadPeerKey,
    #[error("public key peer tak valid (low-order / non-contributory)")]
    BadPublicKey,
    #[error("enkripsi gagal")]
    Encrypt,
    #[error("data tersegel rusak, kunci salah, atau autentikasi gagal")]
    Decrypt,
    #[error("tanda tangan tidak valid atau bukan untuk pesan ini")]
    BadSignature,
}

/// Keypair perangkat. `secret` menyeberang FFI sebagai plaintext pada tiap
/// panggilan `seal`/`open`; crate ini TIDAK menegakkan enkripsi-at-rest. Pemanggil
/// bertanggung jawab menyimpannya terenkripsi dan menghapusnya dari memori.
#[derive(uniffi::Record, Clone)]
pub struct KeyPair {
    pub public: Vec<u8>,
    pub secret: Vec<u8>,
}

enum Which {
    Local,
    Peer,
}

fn to_array(bytes: &[u8], which: Which) -> Result<[u8; KEY_LEN], CryptoError> {
    bytes.try_into().map_err(|_| match which {
        Which::Local => CryptoError::BadLocalKey,
        Which::Peer => CryptoError::BadPeerKey,
    })
}

/// DH statis-statis (dengan cek contributory) → HKDF-SHA256 expand ke 64 byte =
/// dua kunci 32-byte. `my_secret` = secret perangkat ini, `peer_public` = public
/// lawan. Simetris: kedua sisi memperoleh OKM yang sama.
fn derive_okm(my_secret: &[u8], peer_public: &[u8]) -> Result<Zeroizing<[u8; 64]>, CryptoError> {
    let secret = StaticSecret::from(to_array(my_secret, Which::Local)?);
    let peer = PublicKey::from(to_array(peer_public, Which::Peer)?);
    let shared = secret.diffie_hellman(&peer);
    if !shared.was_contributory() {
        return Err(CryptoError::BadPublicKey);
    }
    let hk = Hkdf::<Sha256>::new(None, shared.as_bytes());
    let mut okm = Zeroizing::new([0u8; 64]);
    // expand gagal hanya bila panjang keluaran > 255*32; 64 selalu aman.
    hk.expand(HKDF_INFO, okm.as_mut())
        .map_err(|_| CryptoError::Encrypt)?;
    Ok(okm)
}

/// Pilih kunci arah pengirim→penerima dari OKM. Kedua sisi memanggil dengan
/// pasangan (sender_public, recipient_public) yang sama → indeks yang sama.
/// Pengirim "lebih rendah" (public lebih kecil lexicografis) pakai paruh pertama.
fn directional_key(
    okm: &[u8; 64],
    sender_public: &[u8],
    recipient_public: &[u8],
) -> Zeroizing<[u8; KEY_LEN]> {
    let slice = if sender_public < recipient_public {
        &okm[0..KEY_LEN]
    } else {
        &okm[KEY_LEN..]
    };
    let mut k = Zeroizing::new([0u8; KEY_LEN]);
    k.copy_from_slice(slice);
    k
}

fn aead_seal(key: &[u8; KEY_LEN], aad: &[u8], plaintext: &[u8]) -> Result<Vec<u8>, CryptoError> {
    let cipher = XChaCha20Poly1305::new(Key::from_slice(key));
    let mut nonce = [0u8; NONCE_LEN];
    OsRng.fill_bytes(&mut nonce);
    let ct = cipher
        .encrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: plaintext,
                aad,
            },
        )
        .map_err(|_| CryptoError::Encrypt)?;
    let mut out = Vec::with_capacity(NONCE_LEN + ct.len());
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&ct);
    Ok(out)
}

fn aead_open(key: &[u8; KEY_LEN], aad: &[u8], sealed: &[u8]) -> Result<Vec<u8>, CryptoError> {
    if sealed.len() < NONCE_LEN {
        return Err(CryptoError::Decrypt);
    }
    let cipher = XChaCha20Poly1305::new(Key::from_slice(key));
    let (nonce, ct) = sealed.split_at(NONCE_LEN);
    cipher
        .decrypt(XNonce::from_slice(nonce), Payload { msg: ct, aad })
        .map_err(|_| CryptoError::Decrypt)
}

/// AEAD simetris berkunci-langsung (XChaCha20-Poly1305), untuk kanal yang
/// kuncinya datang dari luar DH statis — mis. kanal pairing SPAKE2. Tag auth
/// berfungsi sekaligus sebagai konfirmasi kunci.
pub(crate) fn seal_with_key(
    key: &[u8; KEY_LEN],
    aad: &[u8],
    plaintext: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    aead_seal(key, aad, plaintext)
}

pub(crate) fn open_with_key(
    key: &[u8; KEY_LEN],
    aad: &[u8],
    sealed: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    aead_open(key, aad, sealed)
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

/// Verifikasi tanda tangan Ed25519 atas `message` dengan `public_key` (32 byte).
/// Gagal tertutup: kunci atau tanda tangan yang salah bentuk ditolak.
#[uniffi::export]
pub fn verify_signature(
    public_key: Vec<u8>,
    message: Vec<u8>,
    signature: Vec<u8>,
) -> Result<(), CryptoError> {
    let key: [u8; 32] = public_key
        .as_slice()
        .try_into()
        .map_err(|_| CryptoError::BadPeerKey)?;
    let sig: [u8; 64] = signature
        .as_slice()
        .try_into()
        .map_err(|_| CryptoError::BadSignature)?;
    let verifying = VerifyingKey::from_bytes(&key).map_err(|_| CryptoError::BadPeerKey)?;
    verifying
        .verify_strict(&message, &Signature::from_bytes(&sig))
        .map_err(|_| CryptoError::BadSignature)
}

/// Segel `plaintext` dari `sender` untuk `recipient_public`, mengautentikasi `aad`.
/// Keluaran: nonce(24) || ciphertext+tag. Buka dengan `aad` yang identik.
#[uniffi::export]
pub fn seal(
    mut sender: KeyPair,
    recipient_public: Vec<u8>,
    aad: Vec<u8>,
    plaintext: Vec<u8>,
) -> Result<Vec<u8>, CryptoError> {
    let result = (|| {
        let okm = derive_okm(&sender.secret, &recipient_public)?;
        let key = directional_key(&okm, &sender.public, &recipient_public);
        aead_seal(&key, &aad, &plaintext)
    })();
    sender.secret.zeroize();
    result
}

/// Buka data tersegel di sisi `recipient` dari `sender_public`, memverifikasi `aad`.
#[uniffi::export]
pub fn open(
    mut recipient: KeyPair,
    sender_public: Vec<u8>,
    aad: Vec<u8>,
    sealed: Vec<u8>,
) -> Result<Vec<u8>, CryptoError> {
    let result = (|| {
        if sealed.len() < NONCE_LEN {
            return Err(CryptoError::Decrypt);
        }
        let okm = derive_okm(&recipient.secret, &sender_public)?;
        let key = directional_key(&okm, &sender_public, &recipient.public);
        aead_open(&key, &aad, &sealed)
    })();
    recipient.secret.zeroize();
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    const AAD: &[u8] = b"sesi#1|anak->ortu";

    #[test]
    fn roundtrip_antar_perangkat() {
        let anak = generate_keypair();
        let ortu = generate_keypair();
        let pesan = b"lokasi: -6.2,106.8".to_vec();

        let sealed = seal(
            anak.clone(),
            ortu.public.clone(),
            AAD.to_vec(),
            pesan.clone(),
        )
        .unwrap();
        let dibuka = open(ortu.clone(), anak.public.clone(), AAD.to_vec(), sealed).unwrap();
        assert_eq!(dibuka, pesan);
    }

    #[test]
    fn plaintext_kosong_roundtrip() {
        let a = generate_keypair();
        let b = generate_keypair();
        let sealed = seal(a.clone(), b.public.clone(), AAD.to_vec(), vec![]).unwrap();
        assert_eq!(
            open(b.clone(), a.public.clone(), AAD.to_vec(), sealed).unwrap(),
            Vec::<u8>::new()
        );
    }

    #[test]
    fn nonce_acak_beda_tiap_seal() {
        let a = generate_keypair();
        let b = generate_keypair();
        let s1 = seal(a.clone(), b.public.clone(), AAD.to_vec(), b"x".to_vec()).unwrap();
        let s2 = seal(a.clone(), b.public.clone(), AAD.to_vec(), b"x".to_vec()).unwrap();
        assert_ne!(s1, s2, "nonce acak harus membuat ciphertext berbeda");
    }

    #[test]
    fn kunci_salah_gagal() {
        let anak = generate_keypair();
        let ortu = generate_keypair();
        let penyusup = generate_keypair();
        let sealed = seal(
            anak.clone(),
            ortu.public.clone(),
            AAD.to_vec(),
            b"rahasia".to_vec(),
        )
        .unwrap();
        let r = open(penyusup.clone(), anak.public.clone(), AAD.to_vec(), sealed);
        assert!(matches!(r, Err(CryptoError::Decrypt)));
    }

    #[test]
    fn aad_beda_gagal() {
        let a = generate_keypair();
        let b = generate_keypair();
        let sealed = seal(
            a.clone(),
            b.public.clone(),
            AAD.to_vec(),
            b"perintah".to_vec(),
        )
        .unwrap();
        // aad berbeda (mis. counter/timestamp lain) → autentikasi tolak.
        let r = open(
            b.clone(),
            a.public.clone(),
            b"sesi#1|ortu->anak".to_vec(),
            sealed,
        );
        assert!(matches!(r, Err(CryptoError::Decrypt)));
    }

    #[test]
    fn kunci_berarah_tidak_bisa_dibalik() {
        // Blob yang disegel anak→ortu tak boleh terbuka seolah ortu→anak:
        // directional_key memilih paruh OKM berbeda untuk arah terbalik.
        let anak = generate_keypair();
        let ortu = generate_keypair();
        let sealed = seal(
            anak.clone(),
            ortu.public.clone(),
            AAD.to_vec(),
            b"arah".to_vec(),
        )
        .unwrap();
        // peran dibalik: anak sebagai penerima, ortu sebagai pengirim.
        let r = open(anak.clone(), ortu.public.clone(), AAD.to_vec(), sealed);
        assert!(matches!(r, Err(CryptoError::Decrypt)));
    }

    #[test]
    fn ciphertext_dirusak_ditolak() {
        let a = generate_keypair();
        let b = generate_keypair();
        let mut sealed = seal(
            a.clone(),
            b.public.clone(),
            AAD.to_vec(),
            b"integritas".to_vec(),
        )
        .unwrap();
        let last = sealed.len() - 1;
        sealed[last] ^= 1; // flip 1 bit di tag/ciphertext
        let r = open(b.clone(), a.public.clone(), AAD.to_vec(), sealed);
        assert!(matches!(r, Err(CryptoError::Decrypt)));
    }

    #[test]
    fn nonce_dirusak_ditolak() {
        let a = generate_keypair();
        let b = generate_keypair();
        let mut sealed = seal(
            a.clone(),
            b.public.clone(),
            AAD.to_vec(),
            b"integritas".to_vec(),
        )
        .unwrap();
        sealed[0] ^= 1; // flip 1 bit di nonce
        let r = open(b.clone(), a.public.clone(), AAD.to_vec(), sealed);
        assert!(matches!(r, Err(CryptoError::Decrypt)));
    }

    #[test]
    fn low_order_public_ditolak() {
        // all-zero adalah low-order point → shared secret non-contributory.
        let a = generate_keypair();
        let r = seal(a.clone(), vec![0u8; 32], AAD.to_vec(), b"x".to_vec());
        assert!(matches!(r, Err(CryptoError::BadPublicKey)));
    }

    #[test]
    fn secret_lokal_salah_panjang_ditolak() {
        let bad = KeyPair {
            public: vec![0u8; 32],
            secret: vec![0u8; 10],
        };
        let r = seal(bad, vec![0u8; 32], AAD.to_vec(), b"x".to_vec());
        assert!(matches!(r, Err(CryptoError::BadLocalKey)));
    }

    #[test]
    fn public_peer_salah_panjang_ditolak() {
        let a = generate_keypair();
        let r = seal(a, vec![0u8; 10], AAD.to_vec(), b"x".to_vec());
        assert!(matches!(r, Err(CryptoError::BadPeerKey)));
    }

    #[test]
    fn sealed_terlalu_pendek_gagal() {
        let a = generate_keypair();
        let b = generate_keypair();
        let r = open(b.clone(), a.public.clone(), AAD.to_vec(), vec![0u8; 5]);
        assert!(matches!(r, Err(CryptoError::Decrypt)));
    }

    #[test]
    fn sealed_hanya_nonce_gagal_auth() {
        // blob tepat NONCE_LEN (24): lolos guard panjang, tapi tanpa tag → auth gagal.
        let a = generate_keypair();
        let b = generate_keypair();
        let r = open(
            b.clone(),
            a.public.clone(),
            AAD.to_vec(),
            vec![0u8; NONCE_LEN],
        );
        assert!(matches!(r, Err(CryptoError::Decrypt)));
    }

    #[test]
    fn tanda_tangan_valid_diterima_yang_lain_ditolak() {
        use ed25519_dalek::{Signer, SigningKey};

        let signing = SigningKey::from_bytes(&[7u8; 32]);
        let public = signing.verifying_key().to_bytes().to_vec();
        let message = b"daftar filter v1".to_vec();
        let signature = signing.sign(&message).to_bytes().to_vec();

        assert_eq!(
            super::verify_signature(public.clone(), message.clone(), signature.clone()),
            Ok(())
        );
        assert_eq!(
            super::verify_signature(public.clone(), b"lain".to_vec(), signature.clone()),
            Err(CryptoError::BadSignature)
        );
        let mut tampered = signature;
        tampered[0] ^= 1;
        assert_eq!(
            super::verify_signature(public.clone(), message.clone(), tampered),
            Err(CryptoError::BadSignature)
        );
        assert_eq!(
            super::verify_signature(vec![0; 31], message.clone(), vec![0; 64]),
            Err(CryptoError::BadPeerKey)
        );
        assert_eq!(
            super::verify_signature(public, message, vec![0; 63]),
            Err(CryptoError::BadSignature)
        );
    }
}
