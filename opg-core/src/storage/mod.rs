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

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::Connection;
use zeroize::Zeroizing;

pub use records::{
    ImportReport, MigrationReport, Record, RecordInput, RecordKind, Report, ReportCount,
    StorageError,
};

/// One open device database. Every operation takes the mutex; a panic in one
/// caller must not make the store unusable for the rest.
#[derive(uniffi::Object)]
pub struct Storage {
    conn: Mutex<Option<Connection>>,
    #[allow(dead_code)] // read by the record operations in the next phase
    key: Zeroizing<[u8; crypto::KEY_LEN]>,
}

#[uniffi::export]
impl Storage {
    /// Opens or creates the database. The pairing secret is not stored.
    #[uniffi::constructor]
    pub fn open(path: String, pairing_secret: Vec<u8>) -> Result<Arc<Self>, StorageError> {
        if path.trim().is_empty() {
            return Err(StorageError::InvalidPath);
        }
        let secret = Zeroizing::new(pairing_secret);
        let key = crypto::derive_data_key(&secret)?;
        let conn = schema::open(std::path::Path::new(&path))?;
        Ok(Arc::new(Self {
            conn: Mutex::new(Some(conn)),
            key,
        }))
    }

    /// Drops the connection. Later calls fail with a controlled error.
    pub fn close(&self) {
        let mut guard = self.lock();
        if let Some(conn) = guard.take() {
            let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE)");
        }
    }
}

impl Storage {
    fn lock(&self) -> MutexGuard<'_, Option<Connection>> {
        // A poisoned lock only means one caller panicked; the connection is intact.
        self.conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

pub(crate) fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|since| since.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempDir(std::path::PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!(
                "opg-storage-{}-{}-{}",
                std::process::id(),
                name,
                rand::random::<u64>()
            ));
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn db(&self) -> String {
            self.0.join("opg.db").to_string_lossy().into_owned()
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    const SECRET: [u8; 16] = [3u8; 16];

    #[test]
    fn opens_an_empty_database_and_reopens_it() {
        let dir = TempDir::new("reopen");
        let path = dir.db();
        let storage = Storage::open(path.clone(), SECRET.to_vec()).unwrap();
        {
            let guard = storage.lock();
            let conn = guard.as_ref().unwrap();
            let mode: String = conn
                .query_row("PRAGMA journal_mode", [], |row| row.get(0))
                .unwrap();
            assert_eq!(mode, "wal");
            let version: u32 = conn
                .pragma_query_value(None, "user_version", |row| row.get(0))
                .unwrap();
            assert_eq!(version, schema::SCHEMA_VERSION);
        }
        storage.close();
        assert!(storage.lock().is_none());
        let again = Storage::open(path, SECRET.to_vec()).unwrap();
        again.close();
    }

    #[test]
    fn a_newer_schema_is_refused() {
        let dir = TempDir::new("too-new");
        let path = dir.db();
        let conn = Connection::open(&path).unwrap();
        conn.pragma_update(None, "user_version", schema::SCHEMA_VERSION + 1)
            .unwrap();
        drop(conn);
        assert!(matches!(
            Storage::open(path, SECRET.to_vec()),
            Err(StorageError::SchemaTooNew)
        ));
    }

    #[test]
    fn a_short_secret_is_refused() {
        let dir = TempDir::new("short-secret");
        assert!(matches!(
            Storage::open(dir.db(), vec![1u8; crypto::MIN_SECRET_LEN - 1]),
            Err(StorageError::KeyInvalid)
        ));
        assert!(!std::path::Path::new(&dir.db()).exists());
    }

    #[test]
    fn a_poisoned_mutex_is_recovered() {
        let dir = TempDir::new("poison");
        let storage = Storage::open(dir.db(), SECRET.to_vec()).unwrap();
        let held = storage.clone();
        let _ = std::thread::spawn(move || {
            let _guard = held.conn.lock().unwrap();
            panic!("poison the lock");
        })
        .join();
        storage.close();
        assert!(storage.lock().is_none());
    }
}
