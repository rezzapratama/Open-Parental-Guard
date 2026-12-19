//! opg-core — inti bersama Pagari Saja.
//!
//! M0 scaffold: crypto E2E (X25519 + ChaCha20-Poly1305) dan pairing.
//! Diekspos ke Kotlin/Swift via UniFFI; dipakai desktop (Tauri) sebagai crate langsung.

uniffi::setup_scaffolding!();

mod crypto;
pub mod detect;
pub mod events;
mod guardian;
pub mod location;
pub mod media;
mod pairing;
pub mod policy;
mod session;
pub mod storage;
pub mod webfilter;
mod wire;

pub use crypto::{generate_keypair, open, seal, CryptoError, KeyPair};
pub use guardian::{
    wipe, GuardianCredential, GuardianError, RecoveryCode, MIN_CREDENTIAL_LEN, RECOVERY_CODE_GROUPS,
};
pub use pairing::{
    generate_pairing_code, pair_begin, pair_exchange, pair_finish, AttemptVerdict, PairedPeer,
    PairingAttempts, PairingAwaitingIdentity, PairingError, PairingRole, PairingStarted,
    PairingTicket, TicketState, PAIRING_TTL_MS,
};
pub use session::{
    establish_session_id, grant_consent, grant_silent_mode, revoke_silent_mode, session_nonce,
    silent_mode_active, ConsentKind, ConsentRecord, RemoteKind, RemoteOutcome, RemoteSession,
    RemoteSessionLog, Session, SessionError, MAX_REMOTE_ID_LEN, REMOTE_SESSION_MAX_MS,
};

/// True for an emergency number. The phone uses this before any fail-closed
/// default, so 112 is never rejected even when no rules are loaded.
#[uniffi::export]
pub fn is_emergency_number(number: &str) -> bool {
    policy::matcher::is_emergency(number)
}
pub use storage::{
    ImportReport, MigrationReport, Record, RecordInput, RecordKind, Report, ReportCount, Storage,
    StorageError,
};
pub use wire::{
    decode_frame, encode_frame, SyncBatch, SyncError, SyncRecord, WireError, MAX_BATCH_RECORDS,
    MAX_FRAME, SYNC_VERSION,
};
