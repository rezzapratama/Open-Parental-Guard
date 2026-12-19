//! Database schema and opening a device database.

use std::path::Path;
use std::time::Duration;

use rand::{rngs::OsRng, RngCore};
use rusqlite::Connection;

use super::records::StorageError;

pub const SCHEMA_VERSION: u32 = 1;

const RECORDS_DDL: &str = "
CREATE TABLE IF NOT EXISTS records (
    id TEXT PRIMARY KEY NOT NULL,
    kind TEXT NOT NULL,
    device_id TEXT NOT NULL,
    occurred_at_ms INTEGER NOT NULL,
    nonce BLOB NOT NULL,
    payload BLOB NOT NULL
);
CREATE INDEX IF NOT EXISTS records_kind_time ON records(kind, occurred_at_ms);
CREATE INDEX IF NOT EXISTS records_time ON records(occurred_at_ms);
CREATE TABLE IF NOT EXISTS meta (
    key TEXT PRIMARY KEY NOT NULL,
    value BLOB NOT NULL
);
";

/// Opens or creates the database at `path` and makes sure its schema is usable.
pub fn open(path: &Path) -> Result<Connection, StorageError> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|_| StorageError::InvalidPath)?;
        }
    }
    let mut conn = Connection::open(path).map_err(|_| StorageError::OpenFailed)?;
    conn.busy_timeout(Duration::from_secs(5))
        .map_err(|_| StorageError::OpenFailed)?;
    let mode: String = conn
        .query_row("PRAGMA journal_mode=WAL", [], |row| row.get(0))
        .map_err(|_| StorageError::OpenFailed)?;
    if !mode.eq_ignore_ascii_case("wal") {
        return Err(StorageError::OpenFailed);
    }
    conn.pragma_update(None, "foreign_keys", true)
        .map_err(|_| StorageError::OpenFailed)?;

    let version: u32 = conn
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(|_| StorageError::OpenFailed)?;
    if version > SCHEMA_VERSION {
        return Err(StorageError::SchemaTooNew);
    }
    if version == 0 {
        initialize(&mut conn)?;
    }
    Ok(conn)
}

fn initialize(conn: &mut Connection) -> Result<(), StorageError> {
    let tx = conn.transaction().map_err(|_| StorageError::OpenFailed)?;
    tx.execute_batch(RECORDS_DDL)
        .map_err(|_| StorageError::OpenFailed)?;

    let mut salt = [0u8; 32];
    OsRng.fill_bytes(&mut salt);
    let entries: [(&str, Vec<u8>); 3] = [
        ("schema_version", SCHEMA_VERSION.to_be_bytes().to_vec()),
        ("kdf_salt", salt.to_vec()),
        ("created_at_ms", super::now_ms().to_be_bytes().to_vec()),
    ];
    for (key, value) in entries {
        tx.execute(
            "INSERT OR IGNORE INTO meta(key, value) VALUES (?1, ?2)",
            rusqlite::params![key, value],
        )
        .map_err(|_| StorageError::OpenFailed)?;
    }
    tx.pragma_update(None, "user_version", SCHEMA_VERSION)
        .map_err(|_| StorageError::OpenFailed)?;
    tx.commit().map_err(|_| StorageError::OpenFailed)
}
