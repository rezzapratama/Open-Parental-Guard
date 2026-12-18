//! Pairing anak↔ortu: kode 6 digit + handshake SPAKE2 (PAKE).
//!
//! Kode = password SPAKE2 → kunci bersama hanya bila kedua sisi pakai kode sama.
//! Identitas (public X25519 jangka-panjang + nama) ditukar **di bawah** kunci
//! SPAKE2 (AEAD): tag auth sekaligus mengonfirmasi kode. Kode salah → AEAD gagal
//! → `CodeMismatch`, tak pernah membocorkan kode. SPAKE2 membuat kode hanya bisa
//! ditebak *online* (dibatasi lockout di `PairingAttempts`), bukan offline.
//!
//! Modul ini MURNI (tanpa I/O): menghasilkan & mengonsumsi byte pesan. Transport
//! (TCP) yang mengantarnya ada di crate `opg-net`.

use crate::crypto::{open_with_key, seal_with_key, KeyPair};
use hkdf::Hkdf;
use rand::{rngs::OsRng, RngCore};
use sha2::Sha256;
use spake2::{Ed25519Group, Identity, Password, Spake2};
use zeroize::Zeroizing;

const PAIR_CHANNEL_INFO: &[u8] = b"opg-core/v1 pairing channel";
const PAIR_ID_AAD: &[u8] = b"opg-core/v1 pairing identity";
const ID_A: &[u8] = b"opg-A";
const ID_B: &[u8] = b"opg-B";
const PUBLIC_LEN: usize = 32;

/// Kode pairing 6 digit, nol di depan dipertahankan (mis. "007421").
#[uniffi::export]
pub fn generate_pairing_code() -> String {
    // 0..=999_999 seragam, tolak bias modulo.
    let n = loop {
        let v = OsRng.next_u32();
        // 4_294_000_000 adalah kelipatan 1_000_000 terbesar di bawah 2^32.
        if v < 4_294_000_000 {
            break v % 1_000_000;
        }
    };
    format!("{n:06}")
}

/// Peran handshake. A & B harus berlawanan di dua perangkat (mis. ortu=A, anak=B).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PairingRole {
    A,
    B,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum PairingError {
    #[error("pesan handshake rusak")]
    BadMessage,
    #[error("kode pairing tak cocok")]
    CodeMismatch,
    #[error("kode pairing kedaluwarsa")]
    Expired,
    #[error("kode pairing sudah dipakai")]
    AlreadyRedeemed,
}

/// Kode pairing berlaku satu kali selama 10 menit.
pub const PAIRING_TTL_MS: u64 = 10 * 60 * 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TicketState {
    Active,
    Expired,
    Redeemed,
}

/// Tiket kode sekali pakai. Satu tiket per perangkat anak; orang tua boleh
/// membuat banyak tiket berurutan untuk memasangkan beberapa anak.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairingTicket {
    code: String,
    created_at_ms: u64,
    redeemed: bool,
}

impl PairingTicket {
    pub fn new(code: impl Into<String>, now_ms: u64) -> Self {
        Self {
            code: code.into(),
            created_at_ms: now_ms,
            redeemed: false,
        }
    }

    pub fn state(&self, now_ms: u64) -> TicketState {
        if self.redeemed {
            TicketState::Redeemed
        } else if now_ms.saturating_sub(self.created_at_ms) >= PAIRING_TTL_MS {
            TicketState::Expired
        } else {
            TicketState::Active
        }
    }

    /// Pakai kode sekali. Gagal jika kedaluwarsa, sudah dipakai, atau salah.
    pub fn redeem(&mut self, code: &str, now_ms: u64) -> Result<(), PairingError> {
        match self.state(now_ms) {
            TicketState::Redeemed => return Err(PairingError::AlreadyRedeemed),
            TicketState::Expired => return Err(PairingError::Expired),
            TicketState::Active => {}
        }
        if code != self.code {
            return Err(PairingError::CodeMismatch);
        }
        self.redeemed = true;
        Ok(())
    }
}

/// Perangkat lawan yang berhasil dipasangkan (dipercaya).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairedPeer {
    pub public: Vec<u8>,
    pub name: String,
}

/// State setelah langkah 1 (pesan SPAKE2 terkirim), menunggu pesan SPAKE2 lawan.
pub struct PairingStarted {
    spake: Spake2<Ed25519Group>,
}

/// State setelah langkah 2 (identitas terkirim), menunggu identitas lawan.
pub struct PairingAwaitingIdentity {
    channel_key: Zeroizing<[u8; 32]>,
}

/// Langkah 1: mulai SPAKE2. Kembalikan state + pesan SPAKE2 untuk dikirim ke lawan.
pub fn pair_begin(code: &str, role: PairingRole) -> (PairingStarted, Vec<u8>) {
    let pw = Password::new(code.as_bytes());
    let (spake, msg) = match role {
        PairingRole::A => {
            Spake2::<Ed25519Group>::start_a(&pw, &Identity::new(ID_A), &Identity::new(ID_B))
        }
        PairingRole::B => {
            Spake2::<Ed25519Group>::start_b(&pw, &Identity::new(ID_A), &Identity::new(ID_B))
        }
    };
    (PairingStarted { spake }, msg)
}

/// Langkah 2: terima pesan SPAKE2 lawan → selesaikan SPAKE2, turunkan kunci kanal,
/// kirim identitas sendiri (public + nama) ter-enkripsi di bawah kunci kanal.
pub fn pair_exchange(
    started: PairingStarted,
    me: &KeyPair,
    name: &str,
    peer_spake_msg: Vec<u8>,
) -> Result<(PairingAwaitingIdentity, Vec<u8>), PairingError> {
    let spake_key = started
        .spake
        .finish(&peer_spake_msg)
        .map_err(|_| PairingError::BadMessage)?;
    let hk = Hkdf::<Sha256>::new(None, &spake_key);
    let mut channel_key = Zeroizing::new([0u8; 32]);
    hk.expand(PAIR_CHANNEL_INFO, channel_key.as_mut())
        .map_err(|_| PairingError::BadMessage)?;

    let mut payload = Vec::with_capacity(PUBLIC_LEN + name.len());
    payload.extend_from_slice(&me.public);
    payload.extend_from_slice(name.as_bytes());
    let sealed =
        seal_with_key(&channel_key, PAIR_ID_AAD, &payload).map_err(|_| PairingError::BadMessage)?;
    Ok((PairingAwaitingIdentity { channel_key }, sealed))
}

/// Langkah 3: terima identitas lawan → buka di bawah kunci kanal. Gagal buka =
/// kode tak cocok (kode salah / penyerang). Sukses = peer dipercaya.
pub fn pair_finish(
    state: PairingAwaitingIdentity,
    peer_identity_sealed: Vec<u8>,
) -> Result<PairedPeer, PairingError> {
    let payload = open_with_key(&state.channel_key, PAIR_ID_AAD, &peer_identity_sealed)
        .map_err(|_| PairingError::CodeMismatch)?;
    if payload.len() < PUBLIC_LEN {
        return Err(PairingError::BadMessage);
    }
    let (public, name) = payload.split_at(PUBLIC_LEN);
    let name = String::from_utf8(name.to_vec()).map_err(|_| PairingError::BadMessage)?;
    Ok(PairedPeer {
        public: public.to_vec(),
        name,
    })
}

/// Batas percobaan pairing (anti brute-force online kode 6 digit). Logika murni;
/// pemanggil (layer sesi/transport) yang memegang waktu & mempersist state.
const MAX_FAILS: u32 = 5;
const BASE_LOCK_MS: u64 = 30_000;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PairingAttempts {
    fails: u32,
    locked_until_ms: Option<u64>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum AttemptVerdict {
    /// Boleh mencoba sekarang.
    Allow,
    /// Terkunci; sisa milidetik sampai boleh mencoba lagi.
    LockedFor(u64),
}

impl PairingAttempts {
    pub fn new() -> Self {
        Self::default()
    }

    /// Verdict untuk `now_ms` tanpa mengubah state.
    pub fn check(&self, now_ms: u64) -> AttemptVerdict {
        match self.locked_until_ms {
            Some(until) if until > now_ms => AttemptVerdict::LockedFor(until - now_ms),
            _ => AttemptVerdict::Allow,
        }
    }

    /// Catat satu percobaan gagal. Setelah `MAX_FAILS`, kunci dengan backoff
    /// berlipat (30s, 60s, 120s, …). Kembalikan verdict terkini.
    pub fn register_fail(&mut self, now_ms: u64) -> AttemptVerdict {
        self.fails = self.fails.saturating_add(1);
        if self.fails >= MAX_FAILS {
            let shift = (self.fails - MAX_FAILS).min(16);
            let lock = BASE_LOCK_MS.saturating_mul(1u64 << shift);
            self.locked_until_ms = Some(now_ms.saturating_add(lock));
        }
        self.check(now_ms)
    }

    /// Reset setelah pairing sukses.
    pub fn reset(&mut self) {
        self.fails = 0;
        self.locked_until_ms = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::generate_keypair;

    #[test]
    fn selalu_enam_digit() {
        let mut saw_leading_zero = false;
        for _ in 0..2_000 {
            let kode = generate_pairing_code();
            assert_eq!(kode.len(), 6, "kode = {kode}");
            assert!(kode.chars().all(|c| c.is_ascii_digit()), "kode = {kode}");
            // kontrak {n:06}: nilai tetap <= 999_999, nol-depan dipertahankan.
            let v: u32 = kode.parse().expect("kode numerik");
            assert!(v <= 999_999, "kode = {kode}");
            if kode.starts_with('0') {
                saw_leading_zero = true;
            }
        }
        // ~90% peluang per iterasi → praktis pasti; menjaga {n:06} tak diganti to_string().
        assert!(
            saw_leading_zero,
            "kode nol-depan tak pernah muncul dalam 2000 iterasi"
        );
    }

    // Jalankan dua sisi handshake di satu proses. Kembalikan hasil kedua sisi.
    fn jalankan(
        code_a: &str,
        code_b: &str,
    ) -> (
        Result<PairedPeer, PairingError>,
        Result<PairedPeer, PairingError>,
    ) {
        let ortu = generate_keypair();
        let anak = generate_keypair();
        let (sa, msg_a) = pair_begin(code_a, PairingRole::A);
        let (sb, msg_b) = pair_begin(code_b, PairingRole::B);
        let (wa, id_a) = match pair_exchange(sa, &ortu, "ortu", msg_b) {
            Ok(v) => v,
            Err(e) => return (Err(e), Err(PairingError::BadMessage)),
        };
        let (wb, id_b) = match pair_exchange(sb, &anak, "anak", msg_a) {
            Ok(v) => v,
            Err(e) => return (Err(PairingError::BadMessage), Err(e)),
        };
        // ortu membuka identitas anak; anak membuka identitas ortu.
        let pa = pair_finish(wa, id_b).inspect(|p| {
            assert_eq!(p.public, anak.public);
        });
        let pb = pair_finish(wb, id_a).inspect(|p| {
            assert_eq!(p.public, ortu.public);
        });
        (pa, pb)
    }

    #[test]
    fn pairing_sukses_kode_sama() {
        let (pa, pb) = jalankan("123456", "123456");
        assert_eq!(pa.unwrap().name, "anak");
        assert_eq!(pb.unwrap().name, "ortu");
    }

    #[test]
    fn kode_beda_gagal() {
        let (pa, pb) = jalankan("111111", "222222");
        // SPAKE2 selesai di kedua sisi, tapi kunci kanal beda → buka identitas gagal.
        assert_eq!(pa, Err(PairingError::CodeMismatch));
        assert_eq!(pb, Err(PairingError::CodeMismatch));
    }

    #[test]
    fn spake_msg_rusak_tak_pernah_sukses() {
        let ortu = generate_keypair();
        let anak = generate_keypair();
        let (sa, msg_a) = pair_begin("123456", PairingRole::A);
        let (sb, mut msg_b) = pair_begin("123456", PairingRole::B);
        msg_b[1] ^= 1; // rusak pesan SPAKE2 dari B
        match pair_exchange(sa, &ortu, "ortu", msg_b) {
            Err(_) => {} // ditolak di finish SPAKE2 — bagus
            Ok((wa, _id_a)) => {
                // Kalau lolos (point masih valid), kunci kanal pasti beda → finish gagal.
                let (_wb, id_b) = pair_exchange(sb, &anak, "anak", msg_a).unwrap();
                assert!(
                    pair_finish(wa, id_b).is_err(),
                    "tamper SPAKE2 tak boleh sukses pairing"
                );
            }
        }
    }

    #[test]
    fn identitas_rusak_gagal() {
        let ortu = generate_keypair();
        let anak = generate_keypair();
        let (sa, msg_a) = pair_begin("123456", PairingRole::A);
        let (sb, msg_b) = pair_begin("123456", PairingRole::B);
        let (wa, _id_a) = pair_exchange(sa, &ortu, "ortu", msg_b).unwrap();
        let (_wb, mut id_b) = pair_exchange(sb, &anak, "anak", msg_a).unwrap();
        let n = id_b.len() - 1;
        id_b[n] ^= 1; // rusak identitas tersegel
        assert_eq!(pair_finish(wa, id_b), Err(PairingError::CodeMismatch));
    }

    #[test]
    fn lockout_setelah_lima_gagal() {
        let mut a = PairingAttempts::new();
        assert_eq!(a.check(0), AttemptVerdict::Allow);
        // 4 gagal pertama belum mengunci.
        for _ in 0..4 {
            assert_eq!(a.register_fail(0), AttemptVerdict::Allow);
        }
        // gagal ke-5 mengunci.
        assert!(matches!(a.register_fail(0), AttemptVerdict::LockedFor(ms) if ms > 0));
        // masih terkunci sebelum waktu habis.
        assert!(matches!(
            a.check(BASE_LOCK_MS - 1),
            AttemptVerdict::LockedFor(_)
        ));
        // setelah lock lewat → boleh lagi.
        assert_eq!(a.check(BASE_LOCK_MS), AttemptVerdict::Allow);
    }

    #[test]
    fn lockout_backoff_naik_lalu_reset() {
        let mut a = PairingAttempts::new();
        for _ in 0..MAX_FAILS {
            a.register_fail(0);
        }
        let AttemptVerdict::LockedFor(first) = a.check(0) else {
            panic!("harus terkunci");
        };
        // gagal berikutnya memperpanjang lock (backoff berlipat).
        a.register_fail(0);
        let AttemptVerdict::LockedFor(second) = a.check(0) else {
            panic!("harus terkunci");
        };
        assert!(second > first, "backoff harus naik: {second} > {first}");
        // reset setelah sukses.
        a.reset();
        assert_eq!(a.check(0), AttemptVerdict::Allow);
    }

    #[test]
    fn tiket_pairing_kedaluwarsa_setelah_10_menit() {
        let mut ticket = PairingTicket::new("123456", 1_000);
        assert_eq!(ticket.state(1_000), TicketState::Active);
        assert_eq!(
            ticket.state(1_000 + PAIRING_TTL_MS - 1),
            TicketState::Active
        );
        assert_eq!(ticket.state(1_000 + PAIRING_TTL_MS), TicketState::Expired);
        assert_eq!(
            ticket.redeem("123456", 1_000 + PAIRING_TTL_MS),
            Err(PairingError::Expired)
        );
    }

    #[test]
    fn tiket_pairing_sekali_pakai() {
        let mut ticket = PairingTicket::new("123456", 0);
        assert_eq!(ticket.redeem("000000", 1), Err(PairingError::CodeMismatch));
        // kode salah tidak menghabiskan tiket.
        assert_eq!(ticket.state(2), TicketState::Active);
        ticket.redeem("123456", 2).unwrap();
        assert_eq!(ticket.state(3), TicketState::Redeemed);
        assert_eq!(
            ticket.redeem("123456", 3),
            Err(PairingError::AlreadyRedeemed)
        );
    }

    #[test]
    fn banyak_tiket_untuk_banyak_anak() {
        let mut first = PairingTicket::new("111111", 0);
        let mut second = PairingTicket::new("222222", 0);
        first.redeem("111111", 1).unwrap();
        second.redeem("222222", 1).unwrap();
        assert_eq!(first.state(2), TicketState::Redeemed);
        assert_eq!(second.state(2), TicketState::Redeemed);
    }
}
