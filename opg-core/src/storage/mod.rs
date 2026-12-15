//! Local encrypted storage and reports (M3).
//!
//! One SQLite database per device, with each record sealed by an AEAD key
//! derived from the pairing secret. See `specs/003-m3-storage-reports/`.

pub mod crypto;
pub mod export;
pub mod migrate;
pub mod records;
pub mod retention;
pub mod schema;
