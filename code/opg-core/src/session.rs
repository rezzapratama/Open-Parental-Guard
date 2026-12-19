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
    #[error("kredensial orang tua tidak sah")]
    Unauthorized,
    #[error("persetujuan tidak aktif")]
    ConsentRequired,
    #[error("permintaan sesi jarak jauh tidak sah")]
    InvalidRequest,
}

/// Persetujuan yang harus tercatat sebelum fitur sensitif aktif.
/// Dicabut dengan `revoked_at_ms`, bukan dihapus, agar jejaknya tetap ada.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ConsentKind {
    SilentMode,
    ChatEvidence,
    RemoteSession,
    MessageContent,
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

/// Batas satu sesi jarak jauh, apa pun yang diminta orang tua.
pub const REMOTE_SESSION_MAX_MS: u64 = 5 * 60_000;
/// Panjang maksimum id sesi.
pub const MAX_REMOTE_ID_LEN: usize = 64;

/// Jenis media sesi jarak jauh.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoteKind {
    CameraFront,
    CameraBack,
    Microphone,
    Screen,
}

/// Bagaimana satu sesi jarak jauh berakhir.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoteOutcome {
    Completed,
    TimedOut,
    PermissionRevoked,
    Denied,
}

/// Catatan satu sesi: waktu, jenis, durasi, hasil, ukuran.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteSessionLog {
    pub id: String,
    pub kind: RemoteKind,
    pub started_at_ms: u64,
    pub ended_at_ms: u64,
    pub outcome: RemoteOutcome,
    pub bytes: u64,
}

impl RemoteSessionLog {
    pub fn duration_ms(&self) -> u64 {
        self.ended_at_ms.saturating_sub(self.started_at_ms)
    }
}

/// Sesi kamera, mikrofon, atau layar yang sedang berjalan.
///
/// Sesi hanya mulai dengan kredensial orang tua dan consent aktif. Sesi
/// berakhir sendiri saat batas waktu habis atau izin platform dicabut.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteSession {
    id: String,
    kind: RemoteKind,
    started_at_ms: u64,
    expires_at_ms: u64,
    log: Option<RemoteSessionLog>,
}

impl RemoteSession {
    /// Memulai sesi. `requested_ms = 0` berarti batas maksimum.
    pub fn start(
        id: &str,
        kind: RemoteKind,
        now_ms: u64,
        requested_ms: u64,
        credential_ok: bool,
        consent_active: bool,
    ) -> Result<Self, SessionError> {
        if !credential_ok {
            return Err(SessionError::Unauthorized);
        }
        if !consent_active {
            return Err(SessionError::ConsentRequired);
        }
        if !valid_remote_id(id) {
            return Err(SessionError::InvalidRequest);
        }
        let duration = if requested_ms == 0 {
            REMOTE_SESSION_MAX_MS
        } else {
            requested_ms.min(REMOTE_SESSION_MAX_MS)
        };
        Ok(Self {
            id: id.to_string(),
            kind,
            started_at_ms: now_ms,
            expires_at_ms: now_ms.saturating_add(duration),
            log: None,
        })
    }

    pub fn is_active(&self, now_ms: u64) -> bool {
        self.log.is_none() && now_ms < self.expires_at_ms
    }

    pub fn kind(&self) -> RemoteKind {
        self.kind
    }

    pub fn log(&self) -> Option<&RemoteSessionLog> {
        self.log.as_ref()
    }

    /// Diperiksa berkala oleh shim. Menutup sesi saat izin dicabut atau waktu habis.
    pub fn check(&mut self, now_ms: u64, permission_active: bool) -> Option<RemoteSessionLog> {
        if self.log.is_some() {
            return self.log.clone();
        }
        if !permission_active {
            return self.end(now_ms, RemoteOutcome::PermissionRevoked, 0);
        }
        if now_ms >= self.expires_at_ms {
            return self.end(now_ms, RemoteOutcome::TimedOut, 0);
        }
        None
    }

    /// Menutup sesi lebih awal, misalnya setelah tangkapan selesai.
    pub fn finish(&mut self, now_ms: u64, bytes: u64) -> RemoteSessionLog {
        self.end(now_ms, RemoteOutcome::Completed, bytes)
            .expect("finish always ends an open session")
    }

    /// Menolak sesi dan mencatat alasannya.
    pub fn deny(&mut self, now_ms: u64) -> RemoteSessionLog {
        self.end(now_ms, RemoteOutcome::Denied, 0)
            .expect("deny always ends an open session")
    }

    fn end(&mut self, now_ms: u64, outcome: RemoteOutcome, bytes: u64) -> Option<RemoteSessionLog> {
        if self.log.is_some() {
            return self.log.clone();
        }
        let ended_at_ms = now_ms.clamp(self.started_at_ms, self.expires_at_ms);
        let log = RemoteSessionLog {
            id: self.id.clone(),
            kind: self.kind,
            started_at_ms: self.started_at_ms,
            ended_at_ms,
            outcome,
            bytes,
        };
        self.log = Some(log.clone());
        Some(log)
    }
}

fn valid_remote_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_REMOTE_ID_LEN
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// True bila mode senyap boleh aktif: consent tercatat, belum dicabut, dan waktunya masuk akal.
pub fn silent_mode_active(consent: Option<&ConsentRecord>, now_ms: u64) -> bool {
    matches!(consent, Some(c) if c.kind == ConsentKind::SilentMode && c.is_active(now_ms))
}

/// Mencatat persetujuan mode senyap. Kredensial orang tua wajib.
pub fn grant_silent_mode(credential_ok: bool, now_ms: u64) -> Result<ConsentRecord, SessionError> {
    grant_consent(ConsentKind::SilentMode, credential_ok, now_ms)
}

/// Mencatat persetujuan jenis apa pun. Kredensial orang tua wajib.
pub fn grant_consent(
    kind: ConsentKind,
    credential_ok: bool,
    now_ms: u64,
) -> Result<ConsentRecord, SessionError> {
    if !credential_ok {
        return Err(SessionError::Unauthorized);
    }
    Ok(ConsentRecord {
        kind,
        granted_at_ms: now_ms,
        revoked_at_ms: None,
    })
}

/// Mencabut consent mode senyap. Konsen yang sudah dicabut tidak berubah lagi.
pub fn revoke_silent_mode(consent: &mut ConsentRecord, now_ms: u64) {
    if consent.kind == ConsentKind::SilentMode {
        consent.revoke(now_ms);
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

    #[test]
    fn remote_session_needs_credential_and_consent() {
        assert_eq!(
            RemoteSession::start("s1", RemoteKind::CameraFront, 0, 0, false, true),
            Err(SessionError::Unauthorized)
        );
        assert_eq!(
            RemoteSession::start("s1", RemoteKind::CameraFront, 0, 0, true, false),
            Err(SessionError::ConsentRequired)
        );
        assert!(RemoteSession::start("s1", RemoteKind::CameraFront, 0, 0, true, true).is_ok());
    }

    #[test]
    fn remote_session_ends_when_permission_is_revoked() {
        let mut s =
            RemoteSession::start("s1", RemoteKind::Microphone, 1_000, 60_000, true, true).unwrap();
        assert!(s.check(2_000, true).is_none());
        let log = s.check(3_000, false).unwrap();
        assert_eq!(log.outcome, RemoteOutcome::PermissionRevoked);
        assert_eq!(log.duration_ms(), 2_000);
        assert!(!s.is_active(3_500));
        // Sesi tertutup tidak berubah lagi.
        assert_eq!(s.check(9_999, true), Some(log));
    }

    #[test]
    fn remote_session_times_out_at_the_cap() {
        let mut s =
            RemoteSession::start("s2", RemoteKind::Screen, 0, u64::MAX, true, true).unwrap();
        assert!(s.check(REMOTE_SESSION_MAX_MS - 1, true).is_none());
        let log = s.check(REMOTE_SESSION_MAX_MS, true).unwrap();
        assert_eq!(log.outcome, RemoteOutcome::TimedOut);
        assert_eq!(log.ended_at_ms, REMOTE_SESSION_MAX_MS);
    }

    #[test]
    fn remote_session_finish_records_bytes_and_duration() {
        let mut s =
            RemoteSession::start("s3", RemoteKind::CameraBack, 500, 10_000, true, true).unwrap();
        let log = s.finish(2_500, 1234);
        assert_eq!(log.outcome, RemoteOutcome::Completed);
        assert_eq!(log.bytes, 1234);
        assert_eq!(log.duration_ms(), 2_000);
        assert_eq!(s.log(), Some(&log));
    }

    #[test]
    fn silent_mode_needs_recorded_guardian_consent() {
        assert!(!silent_mode_active(None, 1_000));
        assert_eq!(
            grant_silent_mode(false, 1_000),
            Err(SessionError::Unauthorized)
        );
        let consent = grant_silent_mode(true, 1_000).unwrap();
        assert!(!silent_mode_active(Some(&consent), 999));
        assert!(silent_mode_active(Some(&consent), 1_000));
        let mut revoked = consent;
        revoke_silent_mode(&mut revoked, 2_000);
        assert!(!silent_mode_active(Some(&revoked), 2_000));
        // Jenis consent lain tidak pernah mengaktifkan mode senyap.
        let other = ConsentRecord {
            kind: ConsentKind::ChatEvidence,
            granted_at_ms: 0,
            revoked_at_ms: None,
        };
        assert!(!silent_mode_active(Some(&other), 1));
    }
}
