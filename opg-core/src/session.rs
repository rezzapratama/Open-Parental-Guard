//! Sesi E2E anak↔ortu di atas `seal`/`open`. Layer inilah (jawaban K3 review)
//! yang mengikat **session_id epoch + identitas pengirim + counter + timestamp**
//! ke AAD. Anti-replay ditegakkan oleh **counter strict-increasing** (per epoch);
//! `ts` diautentikasi di AAD (anti-tamper + hook kesegaran mendatang) tetapi
//! belum dicek jendela waktunya. Murni & tanpa I/O: pesan = `ctr(8) || ts(8) ||
//! sealed`; framing untuk TCP ditangani `wire`/`opg-net`.
//!
//! Catatan: anti-replay bersifat *strict-increasing* (ctr harus naik). Frame
//! yang datang tak-urut/lebih tua ditolak — cukup untuk kanal TCP terurut M1;
//! jendela toleransi bisa ditambah bila transport tak-terurut dipakai nanti.

use crate::crypto::{open, seal, KeyPair};
use rand::rngs::OsRng;
use rand::RngCore;
use sha2::{Digest, Sha256};

const AAD_PREFIX: &[u8] = b"opg-core/v1 session";
const FP_LEN: usize = 8;
const SID_LEN: usize = 16;
const META_LEN: usize = 16; // ctr(8) + ts(8)

/// Nonce establish sesi: 16 byte acak, dikirim sekali per koneksi.
pub fn session_nonce() -> [u8; SID_LEN] {
    let mut n = [0u8; SID_LEN];
    OsRng.fill_bytes(&mut n);
    n
}

/// Sepakati `session_id` dari dua nonce (urutan-independen: hash atas (lo||hi)).
/// Kedua peer menghitung nilai yang sama tanpa peduli siapa A/B.
pub fn establish_session_id(a: &[u8; SID_LEN], b: &[u8; SID_LEN]) -> [u8; SID_LEN] {
    let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
    let mut h = Sha256::new();
    h.update(b"opg-core/v1 session-id");
    h.update(lo);
    h.update(hi);
    let d = h.finalize();
    let mut id = [0u8; SID_LEN];
    id.copy_from_slice(&d[..SID_LEN]);
    id
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum SessionError {
    #[error("pesan di-replay atau usang")]
    Replay,
    #[error("meta pesan rusak")]
    BadMeta,
    #[error("dekripsi/autentikasi gagal")]
    Crypto,
}

/// Persetujuan yang harus tercatat sebelum fitur sensitif aktif.
/// Dicabut dengan `revoked_at_ms`, bukan dihapus, agar jejaknya tetap ada.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ConsentKind {
    SilentMode,
    ChatEvidence,
    RemoteSession,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ConsentRecord {
    pub kind: ConsentKind,
    pub granted_at_ms: u64,
    pub revoked_at_ms: Option<u64>,
}

impl ConsentRecord {
    /// Aktif hanya jika sudah diberikan, belum dicabut, dan waktu masuk akal.
    pub fn is_active(&self, now_ms: u64) -> bool {
        self.granted_at_ms <= now_ms
            && match self.revoked_at_ms {
                None => true,
                Some(revoked) => revoked > now_ms && revoked >= self.granted_at_ms,
            }
    }

    pub fn revoke(&mut self, now_ms: u64) {
        self.revoked_at_ms = Some(now_ms.max(self.granted_at_ms));
    }
}

/// Sesi berarah dengan satu peer. Simpan per-pasangan di kedua perangkat.
pub struct Session {
    me: KeyPair,
    peer_public: Vec<u8>,
    session_id: [u8; SID_LEN],
    send_ctr: u64,
    recv_ctr: u64,
}

fn fingerprint(public: &[u8]) -> [u8; FP_LEN] {
    let digest = Sha256::digest(public);
    let mut fp = [0u8; FP_LEN];
    fp.copy_from_slice(&digest[..FP_LEN]);
    fp
}

/// AAD = prefix || session_id || fp(pengirim) || ctr || ts. session_id (epoch
/// per-koneksi) membuat AAD berbeda tiap koneksi walau kunci statis, sehingga
/// frame lama tak bisa di-replay setelah reconnect (recv_ctr reset ke 0).
fn build_aad(session_id: &[u8; SID_LEN], sender_public: &[u8], ctr: u64, ts: u64) -> Vec<u8> {
    let mut aad = Vec::with_capacity(AAD_PREFIX.len() + SID_LEN + FP_LEN + 16);
    aad.extend_from_slice(AAD_PREFIX);
    aad.extend_from_slice(session_id);
    aad.extend_from_slice(&fingerprint(sender_public));
    aad.extend_from_slice(&ctr.to_be_bytes());
    aad.extend_from_slice(&ts.to_be_bytes());
    aad
}

impl Session {
    /// `session_id` harus hasil `establish_session_id` dari nonce segar koneksi ini.
    pub fn new(me: KeyPair, peer_public: Vec<u8>, session_id: [u8; SID_LEN]) -> Self {
        Session {
            me,
            peer_public,
            session_id,
            send_ctr: 0,
            recv_ctr: 0,
        }
    }

    /// Segel `plaintext` untuk peer dengan ctr berikutnya + `now_ms` terikat di AAD.
    pub fn seal_message(&mut self, now_ms: u64, plaintext: &[u8]) -> Result<Vec<u8>, SessionError> {
        let ctr = self.send_ctr + 1;
        let aad = build_aad(&self.session_id, &self.me.public, ctr, now_ms);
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
        let aad = build_aad(&self.session_id, &self.peer_public, ctr, ts);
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
        pasangan_sid(establish_session_id(&session_nonce(), &session_nonce()))
    }

    fn pasangan_sid(sid: [u8; SID_LEN]) -> (Session, Session) {
        let anak = generate_keypair();
        let ortu = generate_keypair();
        let s_anak = Session::new(anak.clone(), ortu.public.clone(), sid);
        let s_ortu = Session::new(ortu.clone(), anak.public.clone(), sid);
        (s_anak, s_ortu)
    }

    #[test]
    fn nonce_urutan_independen() {
        let a = session_nonce();
        let b = session_nonce();
        assert_eq!(establish_session_id(&a, &b), establish_session_id(&b, &a));
        assert_ne!(establish_session_id(&a, &a), establish_session_id(&a, &b));
    }

    #[test]
    fn frame_lama_ditolak_setelah_reconnect() {
        // Koneksi 1: anak kirim frame ctr=1 yang valid.
        let keys_anak = generate_keypair();
        let keys_ortu = generate_keypair();
        let sid1 = establish_session_id(&session_nonce(), &session_nonce());
        let mut anak1 = Session::new(keys_anak.clone(), keys_ortu.public.clone(), sid1);
        let frame = anak1.seal_message(1000, b"allow").unwrap();

        // Reconnect: session_id baru (epoch beda), recv_ctr ortu kembali 0.
        let sid2 = establish_session_id(&session_nonce(), &session_nonce());
        assert_ne!(sid1, sid2);
        let mut ortu2 = Session::new(keys_ortu, keys_anak.public.clone(), sid2);

        // Inject frame lama → AAD pakai sid2 ≠ sid1 → autentikasi gagal, bukan diterima.
        assert_eq!(ortu2.open_message(&frame), Err(SessionError::Crypto));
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

    #[test]
    fn consent_aktif_hanya_setelah_diberikan_dan_sebelum_dicabut() {
        let mut c = ConsentRecord {
            kind: ConsentKind::SilentMode,
            granted_at_ms: 100,
            revoked_at_ms: None,
        };
        assert!(!c.is_active(99));
        assert!(c.is_active(100));
        c.revoke(200);
        assert!(c.is_active(199));
        assert!(!c.is_active(200));
        assert!(!c.is_active(201));
    }

    #[test]
    fn consent_dengan_waktu_rusak_tidak_aktif() {
        let c = ConsentRecord {
            kind: ConsentKind::ChatEvidence,
            granted_at_ms: 500,
            revoked_at_ms: Some(400),
        };
        assert!(!c.is_active(450));
        assert!(!c.is_active(600));
    }
}
