//! Sesi E2E anak↔ortu di atas `seal`/`open`. Layer inilah (jawaban K3 review)
//! yang mengikat **identitas pengirim + counter + timestamp** ke AAD dan
//! menegakkan **anti-replay**. Murni & tanpa I/O: pesan = `ctr(8) || ts(8) ||
//! sealed`; framing untuk TCP ditangani `wire`/`opg-net`.
//!
//! Catatan: anti-replay bersifat *strict-increasing* (ctr harus naik). Frame
//! yang datang tak-urut/lebih tua ditolak — cukup untuk kanal TCP terurut M1;
//! jendela toleransi bisa ditambah bila transport tak-terurut dipakai nanti.

use crate::crypto::{open, seal, KeyPair};
use sha2::{Digest, Sha256};

const AAD_PREFIX: &[u8] = b"opg-core/v1 session";
const FP_LEN: usize = 8;
const META_LEN: usize = 16; // ctr(8) + ts(8)

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum SessionError {
    #[error("pesan di-replay atau usang")]
    Replay,
    #[error("meta pesan rusak")]
    BadMeta,
    #[error("dekripsi/autentikasi gagal")]
    Crypto,
}

/// Sesi berarah dengan satu peer. Simpan per-pasangan di kedua perangkat.
pub struct Session {
    me: KeyPair,
    peer_public: Vec<u8>,
    send_ctr: u64,
    recv_ctr: u64,
}

fn fingerprint(public: &[u8]) -> [u8; FP_LEN] {
    let digest = Sha256::digest(public);
    let mut fp = [0u8; FP_LEN];
    fp.copy_from_slice(&digest[..FP_LEN]);
    fp
}

/// AAD = prefix || fp(pengirim) || ctr || ts. Mengikat asal + kesegaran ke AEAD.
fn build_aad(sender_public: &[u8], ctr: u64, ts: u64) -> Vec<u8> {
    let mut aad = Vec::with_capacity(AAD_PREFIX.len() + FP_LEN + 16);
    aad.extend_from_slice(AAD_PREFIX);
    aad.extend_from_slice(&fingerprint(sender_public));
    aad.extend_from_slice(&ctr.to_be_bytes());
    aad.extend_from_slice(&ts.to_be_bytes());
    aad
}

impl Session {
    pub fn new(me: KeyPair, peer_public: Vec<u8>) -> Self {
        Session {
            me,
            peer_public,
            send_ctr: 0,
            recv_ctr: 0,
        }
    }

    /// Segel `plaintext` untuk peer dengan ctr berikutnya + `now_ms` terikat di AAD.
    pub fn seal_message(&mut self, now_ms: u64, plaintext: &[u8]) -> Result<Vec<u8>, SessionError> {
        let ctr = self.send_ctr + 1;
        let aad = build_aad(&self.me.public, ctr, now_ms);
        let sealed = seal(
            self.me.clone(),
            self.peer_public.clone(),
            aad,
            plaintext.to_vec(),
        )
        .map_err(|_| SessionError::Crypto)?;
        self.send_ctr = ctr;
        let mut out = Vec::with_capacity(META_LEN + sealed.len());
        out.extend_from_slice(&ctr.to_be_bytes());
        out.extend_from_slice(&now_ms.to_be_bytes());
        out.extend_from_slice(&sealed);
        Ok(out)
    }

    /// Buka pesan dari peer. ctr & ts diautentikasi lewat AAD (tamper → Crypto);
    /// ctr tak-naik ditolak sebagai Replay setelah autentikasi.
    pub fn open_message(&mut self, message: &[u8]) -> Result<Vec<u8>, SessionError> {
        if message.len() < META_LEN {
            return Err(SessionError::BadMeta);
        }
        let ctr = u64::from_be_bytes(message[0..8].try_into().expect("8 byte"));
        let ts = u64::from_be_bytes(message[8..16].try_into().expect("8 byte"));
        let sealed = &message[META_LEN..];
        let aad = build_aad(&self.peer_public, ctr, ts);
        let pt = open(
            self.me.clone(),
            self.peer_public.clone(),
            aad,
            sealed.to_vec(),
        )
        .map_err(|_| SessionError::Crypto)?;
        if ctr <= self.recv_ctr {
            return Err(SessionError::Replay);
        }
        self.recv_ctr = ctr;
        Ok(pt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::generate_keypair;

    fn pasangan() -> (Session, Session) {
        let anak = generate_keypair();
        let ortu = generate_keypair();
        let s_anak = Session::new(anak.clone(), ortu.public.clone());
        let s_ortu = Session::new(ortu.clone(), anak.public.clone());
        (s_anak, s_ortu)
    }

    #[test]
    fn roundtrip_berurutan() {
        let (mut anak, mut ortu) = pasangan();
        let m1 = anak.seal_message(1000, b"lokasi: -6.2,106.8").unwrap();
        assert_eq!(ortu.open_message(&m1).unwrap(), b"lokasi: -6.2,106.8");
        let m2 = anak.seal_message(2000, b"pesan kedua").unwrap();
        assert_eq!(ortu.open_message(&m2).unwrap(), b"pesan kedua");
    }

    #[test]
    fn replay_pesan_sama_ditolak() {
        let (mut anak, mut ortu) = pasangan();
        let m1 = anak.seal_message(1000, b"x").unwrap();
        assert_eq!(ortu.open_message(&m1).unwrap(), b"x");
        assert_eq!(ortu.open_message(&m1), Err(SessionError::Replay));
    }

    #[test]
    fn frame_lebih_tua_ditolak() {
        let (mut anak, mut ortu) = pasangan();
        let m1 = anak.seal_message(1000, b"a").unwrap(); // ctr 1
        let m2 = anak.seal_message(2000, b"b").unwrap(); // ctr 2
        assert_eq!(ortu.open_message(&m2).unwrap(), b"b"); // recv_ctr = 2
        assert_eq!(ortu.open_message(&m1), Err(SessionError::Replay)); // ctr 1 < 2
    }

    #[test]
    fn meta_dirusak_gagal_auth() {
        let (mut anak, mut ortu) = pasangan();
        let mut m = anak.seal_message(1000, b"x").unwrap();
        m[0] ^= 1; // rusak ctr di meta → AAD tak cocok dengan yang di-seal
        assert_eq!(ortu.open_message(&m), Err(SessionError::Crypto));
    }

    #[test]
    fn ciphertext_dirusak_gagal_auth() {
        let (mut anak, mut ortu) = pasangan();
        let mut m = anak.seal_message(1000, b"x").unwrap();
        let n = m.len() - 1;
        m[n] ^= 1;
        assert_eq!(ortu.open_message(&m), Err(SessionError::Crypto));
    }

    #[test]
    fn meta_terlalu_pendek() {
        let (_anak, mut ortu) = pasangan();
        assert_eq!(ortu.open_message(&[0u8; 10]), Err(SessionError::BadMeta));
    }
}
