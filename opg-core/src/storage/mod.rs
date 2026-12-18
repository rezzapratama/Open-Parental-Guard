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

use rusqlite::{params, Connection, OptionalExtension};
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
        let storage = Arc::new(Self {
            conn: Mutex::new(Some(conn)),
            key,
        });
        // No prune here: state records are singletons, so a 30-day default would
        // delete settings nobody touched. Callers prune history explicitly.
        Ok(storage)
    }

    /// Drops the connection. Later calls fail with a controlled error.
    pub fn close_connection(&self) {
        let mut guard = self.lock();
        if let Some(conn) = guard.take() {
            let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE)");
        }
    }

    /// Stores a new record. An existing id is refused.
    pub fn append(&self, record: RecordInput) -> Result<(), StorageError> {
        self.write(record, false)
    }

    /// Replaces an existing record, re-encrypting it.
    pub fn update(&self, record: RecordInput) -> Result<(), StorageError> {
        self.write(record, true)
    }

    pub fn delete(&self, id: String) -> Result<bool, StorageError> {
        self.change(|tx| tx.execute("DELETE FROM records WHERE id = ?1", [id]))
            .map(|rows| rows > 0)
    }

    pub fn delete_kind(&self, kind: RecordKind) -> Result<u64, StorageError> {
        self.change(|tx| tx.execute("DELETE FROM records WHERE kind = ?1", [kind.as_str()]))
    }

    pub fn delete_all(&self) -> Result<u64, StorageError> {
        self.change(|tx| tx.execute("DELETE FROM records", []))
    }

    /// Rows in `[from_ms, to_ms)`, newest first, id ascending on a tie.
    pub fn query(
        &self,
        kind: RecordKind,
        from_ms: u64,
        to_ms: u64,
        limit: u32,
        offset: u32,
    ) -> Result<Vec<Record>, StorageError> {
        if limit == 0 || limit > 1000 {
            return Err(StorageError::InvalidRecord);
        }
        let rows: Vec<StoredRow> = {
            let guard = self.lock();
            let conn = guard.as_ref().ok_or(StorageError::Io)?;
            let mut stmt = conn
                .prepare(
                    "SELECT id, kind, device_id, occurred_at_ms, nonce, payload FROM records
                     WHERE kind = ?1 AND occurred_at_ms >= ?2 AND occurred_at_ms < ?3
                     ORDER BY occurred_at_ms DESC, id ASC LIMIT ?4 OFFSET ?5",
                )
                .map_err(|_| StorageError::Io)?;
            let rows = stmt
                .query_map(
                    params![
                        kind.as_str(),
                        to_i64(from_ms),
                        to_i64(to_ms),
                        limit as i64,
                        offset as i64
                    ],
                    |row| {
                        Ok((
                            row.get(0)?,
                            row.get(1)?,
                            row.get(2)?,
                            row.get(3)?,
                            row.get(4)?,
                            row.get(5)?,
                        ))
                    },
                )
                .map_err(|_| StorageError::Io)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|_| StorageError::Io)?;
            rows
        };
        // Decrypt everything before returning: one bad row means no partial result.
        self.decrypt_rows(rows)
    }

    /// Counts per kind over `[from_ms, to_ms)`, every kind present.
    pub fn report(&self, from_ms: u64, to_ms: u64) -> Result<Report, StorageError> {
        let counts = {
            let guard = self.lock();
            let conn = guard.as_ref().ok_or(StorageError::Io)?;
            let mut stmt = conn
                .prepare(
                    "SELECT kind, COUNT(*) FROM records
                     WHERE occurred_at_ms >= ?1 AND occurred_at_ms < ?2 GROUP BY kind",
                )
                .map_err(|_| StorageError::Io)?;
            let rows = stmt
                .query_map(params![to_i64(from_ms), to_i64(to_ms)], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
                })
                .map_err(|_| StorageError::Io)?;
            let mut found = std::collections::HashMap::new();
            for row in rows {
                let (kind, count) = row.map_err(|_| StorageError::Io)?;
                found.insert(kind, count.max(0) as u64);
            }
            RecordKind::ALL
                .into_iter()
                .map(|kind| ReportCount {
                    kind,
                    count: found.remove(kind.as_str()).unwrap_or(0),
                })
                .collect()
        };
        Ok(Report {
            from_ms,
            to_ms,
            generated_at_ms: now_ms(),
            counts,
        })
    }

    /// Deletes records older than each kind's window. Idempotent.
    pub fn prune(&self, now_ms: u64) -> Result<u64, StorageError> {
        let mut guard = self.lock();
        let conn = guard.as_mut().ok_or(StorageError::Io)?;
        retention::prune(conn, now_ms)
    }

    pub fn retention_days(&self, kind: RecordKind) -> Result<u32, StorageError> {
        let guard = self.lock();
        let conn = guard.as_ref().ok_or(StorageError::Io)?;
        retention::days(conn, kind)
    }

    pub fn set_retention_days(&self, kind: RecordKind, days: u32) -> Result<(), StorageError> {
        let mut guard = self.lock();
        let conn = guard.as_mut().ok_or(StorageError::Io)?;
        let tx = conn.transaction().map_err(|_| StorageError::Io)?;
        retention::set_days(&tx, kind, days)?;
        tx.commit().map_err(|_| StorageError::Io)
    }

    /// Writes every record to one passphrase-protected file, atomically.
    pub fn export(&self, path: String, passphrase: String) -> Result<(), StorageError> {
        let records = self.all_records()?;
        export::write(std::path::Path::new(&path), &records, &passphrase)
    }

    /// Merges one export file: new ids are inserted, identical ids skipped,
    /// different ids reported as conflicts. Nothing changes on any error.
    pub fn import(&self, path: String, passphrase: String) -> Result<ImportReport, StorageError> {
        let records = export::read(std::path::Path::new(&path), &passphrase)?;
        let mut guard = self.lock();
        let conn = guard.as_mut().ok_or(StorageError::Io)?;
        let tx = conn.transaction().map_err(|_| StorageError::Io)?;
        let mut report = ImportReport {
            inserted: 0,
            skipped: 0,
            conflicts: Vec::new(),
        };
        for record in records {
            let existing: Option<StoredRow> = tx
                .query_row(
                    "SELECT id, kind, device_id, occurred_at_ms, nonce, payload
                     FROM records WHERE id = ?1",
                    [&record.id],
                    |row| {
                        Ok((
                            row.get(0)?,
                            row.get(1)?,
                            row.get(2)?,
                            row.get(3)?,
                            row.get(4)?,
                            row.get(5)?,
                        ))
                    },
                )
                .optional()
                .map_err(|_| StorageError::Io)?;
            match existing {
                None => {
                    let (nonce, payload) = self.seal(&record.as_input())?;
                    tx.execute(
                        "INSERT INTO records (id, kind, device_id, occurred_at_ms, nonce, payload)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                        params![
                            record.id,
                            record.kind.as_str(),
                            record.device_id,
                            to_i64(record.occurred_at_ms),
                            nonce.to_vec(),
                            payload
                        ],
                    )
                    .map_err(|_| StorageError::Io)?;
                    report.inserted += 1;
                }
                Some(row) => {
                    let stored = self
                        .decrypt_rows(vec![row])?
                        .pop()
                        .ok_or(StorageError::Io)?;
                    if stored == record {
                        report.skipped += 1;
                    } else {
                        report.conflicts.push(record.id);
                    }
                }
            }
        }
        tx.commit().map_err(|_| StorageError::Io)?;
        Ok(report)
    }

    /// Moves the old dashboard JSON files into the store once. Readable files
    /// are renamed to `<name>.migrated`; anything else is left where it is.
    pub fn migrate_legacy_json(&self, dir: String) -> Result<MigrationReport, StorageError> {
        migrate::run(self, std::path::Path::new(&dir), now_ms())
    }
}

impl Storage {
    fn seal(
        &self,
        record: &RecordInput,
    ) -> Result<([u8; crypto::NONCE_LEN], Vec<u8>), StorageError> {
        let (payload, nonce) = crypto::seal(
            &self.key,
            record.kind,
            &record.id,
            &record.device_id,
            record.occurred_at_ms,
            record.payload_json.as_bytes(),
        )?;
        Ok((nonce, payload))
    }

    fn decrypt_rows(&self, rows: Vec<StoredRow>) -> Result<Vec<Record>, StorageError> {
        rows.into_iter()
            .map(|(id, kind_str, device_id, at, nonce, payload)| {
                let kind = RecordKind::parse(&kind_str).ok_or(StorageError::InvalidRecord)?;
                let occurred_at_ms = u64::try_from(at).map_err(|_| StorageError::InvalidRecord)?;
                let plain = crypto::open(
                    &self.key,
                    kind,
                    &id,
                    &device_id,
                    occurred_at_ms,
                    &nonce,
                    &payload,
                )?;
                let payload_json =
                    String::from_utf8(plain).map_err(|_| StorageError::InvalidRecord)?;
                Ok(Record {
                    id,
                    kind,
                    device_id,
                    occurred_at_ms,
                    payload_json,
                })
            })
            .collect()
    }

    fn all_records(&self) -> Result<Vec<Record>, StorageError> {
        let rows: Vec<StoredRow> = {
            let guard = self.lock();
            let conn = guard.as_ref().ok_or(StorageError::Io)?;
            let mut stmt = conn
                .prepare(
                    "SELECT id, kind, device_id, occurred_at_ms, nonce, payload FROM records
                     ORDER BY kind ASC, occurred_at_ms ASC, id ASC",
                )
                .map_err(|_| StorageError::Io)?;
            let rows = stmt
                .query_map([], |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                        row.get(5)?,
                    ))
                })
                .map_err(|_| StorageError::Io)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|_| StorageError::Io)?;
            rows
        };
        self.decrypt_rows(rows)
    }

    fn write(&self, record: RecordInput, replace: bool) -> Result<(), StorageError> {
        record.validate(now_ms())?;
        let (nonce, payload) = self.seal(&record)?;
        let mut guard = self.lock();
        let conn = guard.as_mut().ok_or(StorageError::Io)?;
        let tx = conn.transaction().map_err(|_| StorageError::Io)?;
        let changed = if replace {
            tx.execute(
                "UPDATE records SET kind = ?2, device_id = ?3, occurred_at_ms = ?4,
                 nonce = ?5, payload = ?6 WHERE id = ?1",
                params![
                    record.id,
                    record.kind.as_str(),
                    record.device_id,
                    to_i64(record.occurred_at_ms),
                    nonce.to_vec(),
                    payload
                ],
            )
        } else {
            tx.execute(
                "INSERT OR IGNORE INTO records (id, kind, device_id, occurred_at_ms, nonce, payload)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    record.id,
                    record.kind.as_str(),
                    record.device_id,
                    to_i64(record.occurred_at_ms),
                    nonce.to_vec(),
                    payload
                ],
            )
        }
        .map_err(|_| StorageError::Io)?;
        if changed == 0 {
            return Err(StorageError::InvalidRecord); // the transaction rolls back on drop
        }
        tx.commit().map_err(|_| StorageError::Io)
    }

    fn change(
        &self,
        run: impl FnOnce(&rusqlite::Transaction<'_>) -> rusqlite::Result<usize>,
    ) -> Result<u64, StorageError> {
        let mut guard = self.lock();
        let conn = guard.as_mut().ok_or(StorageError::Io)?;
        let tx = conn.transaction().map_err(|_| StorageError::Io)?;
        let rows = run(&tx).map_err(|_| StorageError::Io)?;
        tx.commit().map_err(|_| StorageError::Io)?;
        Ok(rows as u64)
    }

    fn lock(&self) -> MutexGuard<'_, Option<Connection>> {
        // A poisoned lock only means one caller panicked; the connection is intact.
        self.conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

fn to_i64(ms: u64) -> i64 {
    ms.min(i64::MAX as u64) as i64
}

type StoredRow = (String, String, String, i64, Vec<u8>, Vec<u8>);

pub(crate) fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|since| since.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) struct TempDir(std::path::PathBuf);

    impl TempDir {
        pub(crate) fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!(
                "opg-storage-{}-{}-{}",
                std::process::id(),
                name,
                rand::random::<u64>()
            ));
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        pub(crate) fn db(&self) -> String {
            self.0.join("opg.db").to_string_lossy().into_owned()
        }

        pub(crate) fn dir(&self) -> &std::path::Path {
            &self.0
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
        storage.close_connection();
        assert!(storage.lock().is_none());
        let again = Storage::open(path, SECRET.to_vec()).unwrap();
        again.close_connection();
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
        storage.close_connection();
        assert!(storage.lock().is_none());
    }

    fn record(id: &str, kind: RecordKind, at: u64, payload: &str) -> RecordInput {
        RecordInput {
            id: id.into(),
            kind,
            device_id: "dev".into(),
            occurred_at_ms: at,
            payload_json: payload.into(),
        }
    }

    #[test]
    fn every_kind_round_trips_and_stays_sealed_on_disk() {
        let dir = TempDir::new("roundtrip");
        let path = dir.db();
        let marker = "MARKER-UNIK-12345";
        let storage = Storage::open(path.clone(), SECRET.to_vec()).unwrap();
        for (i, kind) in RecordKind::ALL.into_iter().enumerate() {
            let payload = format!(r#"{{"note":"{marker}-{i}"}}"#);
            storage
                .append(record(&format!("id-{i}"), kind, 1_000 + i as u64, &payload))
                .unwrap();
        }
        for kind in RecordKind::ALL {
            let rows = storage.query(kind, 0, u64::MAX, 1000, 0).unwrap();
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0].kind, kind);
            assert!(rows[0].payload_json.contains(marker));
        }
        storage.close_connection();
        let bytes = std::fs::read(&path).unwrap();
        assert!(!bytes.windows(marker.len()).any(|w| w == marker.as_bytes()));
    }

    #[test]
    fn the_wrong_key_cannot_read() {
        let dir = TempDir::new("wrong-key");
        let path = dir.db();
        let storage = Storage::open(path.clone(), SECRET.to_vec()).unwrap();
        storage
            .append(record("a", RecordKind::Event, now_ms(), "{}"))
            .unwrap();
        storage.close_connection();
        let other = Storage::open(path, vec![4u8; 16]).unwrap();
        assert!(matches!(
            other.query(RecordKind::Event, 0, u64::MAX, 1000, 0),
            Err(StorageError::KeyInvalid)
        ));
    }

    #[test]
    fn one_corrupt_record_hides_the_whole_result() {
        let dir = TempDir::new("corrupt");
        let storage = Storage::open(dir.db(), SECRET.to_vec()).unwrap();
        storage
            .append(record("a", RecordKind::Event, 1, "{}"))
            .unwrap();
        storage
            .append(record("b", RecordKind::Event, 2, "{}"))
            .unwrap();
        {
            let guard = storage.lock();
            let conn = guard.as_ref().unwrap();
            conn.execute("UPDATE records SET payload = X'00' WHERE id = 'a'", [])
                .unwrap();
        }
        assert!(matches!(
            storage.query(RecordKind::Event, 0, u64::MAX, 1000, 0),
            Err(StorageError::KeyInvalid)
        ));
    }

    #[test]
    fn update_and_delete_change_only_their_rows() {
        let dir = TempDir::new("update-delete");
        let storage = Storage::open(dir.db(), SECRET.to_vec()).unwrap();
        storage
            .append(record("a", RecordKind::Event, 10, r#"{"n":1}"#))
            .unwrap();
        storage
            .append(record("b", RecordKind::Domain, 20, r#"{"n":1}"#))
            .unwrap();
        storage
            .update(record("b", RecordKind::Domain, 30, r#"{"n":2}"#))
            .unwrap();
        let rows = storage
            .query(RecordKind::Domain, 0, u64::MAX, 1000, 0)
            .unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].occurred_at_ms, 30);
        assert_eq!(rows[0].payload_json, r#"{"n":2}"#);
        assert!(!storage.delete("missing".into()).unwrap());
        assert!(storage.delete("a".into()).unwrap());
        assert_eq!(storage.delete_kind(RecordKind::Domain).unwrap(), 1);
        storage
            .append(record("c", RecordKind::Keyword, 40, "{}"))
            .unwrap();
        assert_eq!(storage.delete_all().unwrap(), 1);
        assert!(storage
            .query(RecordKind::Keyword, 0, u64::MAX, 1000, 0)
            .unwrap()
            .is_empty());
    }

    #[test]
    fn export_is_complete_before_delete_all() {
        let dir = TempDir::new("export-then-delete");
        let storage = Storage::open(dir.db(), SECRET.to_vec()).unwrap();
        storage
            .append(record("a", RecordKind::Event, 10, "{}"))
            .unwrap();
        storage
            .append(record("b", RecordKind::Domain, 20, r#"{"d":"x"}"#))
            .unwrap();
        let export = dir.dir().join("data.opgex");
        let export = export.to_string_lossy().into_owned();
        storage
            .export(export.clone(), "kata sandi uji".into())
            .unwrap();
        assert_eq!(storage.delete_all().unwrap(), 2);
        storage.import(export, "kata sandi uji".into()).unwrap();
        assert_eq!(
            storage
                .query(RecordKind::Event, 0, u64::MAX, 10, 0)
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            storage
                .query(RecordKind::Domain, 0, u64::MAX, 10, 0)
                .unwrap()
                .len(),
            1
        );
    }

    #[test]
    fn report_counts_each_kind_in_the_half_open_range() {
        let dir = TempDir::new("report");
        let storage = Storage::open(dir.db(), SECRET.to_vec()).unwrap();
        for (id, kind, at) in [
            ("a", RecordKind::Event, 100),
            ("b", RecordKind::Event, 200),
            ("c", RecordKind::Domain, 200),
            ("d", RecordKind::Event, 300),
        ] {
            storage.append(record(id, kind, at, "{}")).unwrap();
        }
        let report = storage.report(100, 300).unwrap();
        assert_eq!(report.from_ms, 100);
        assert_eq!(report.to_ms, 300);
        let count = |kind: RecordKind| {
            report
                .counts
                .iter()
                .find(|entry| entry.kind == kind)
                .map_or(0, |entry| entry.count)
        };
        assert_eq!(count(RecordKind::Event), 2);
        assert_eq!(count(RecordKind::Domain), 1);
        assert_eq!(count(RecordKind::Keyword), 0);
        assert_eq!(report.counts.len(), RecordKind::ALL.len());
        assert!(storage
            .report(500, 500)
            .unwrap()
            .counts
            .iter()
            .all(|entry| entry.count == 0));
    }

    #[test]
    fn ranges_limits_ordering_duplicates_and_future_times_follow_the_contract() {
        let dir = TempDir::new("bounds");
        let storage = Storage::open(dir.db(), SECRET.to_vec()).unwrap();
        storage
            .append(record("b", RecordKind::Event, 100, "{}"))
            .unwrap();
        storage
            .append(record("a", RecordKind::Event, 100, "{}"))
            .unwrap();
        storage
            .append(record("newer", RecordKind::Event, 200, "{}"))
            .unwrap();

        let ids = |from, to, limit| {
            storage
                .query(RecordKind::Event, from, to, limit, 0)
                .unwrap()
                .into_iter()
                .map(|row| row.id)
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(100, 300, 1000), vec!["newer", "a", "b"]);
        assert_eq!(ids(100, 200, 1000), vec!["a", "b"]);
        assert_eq!(ids(200, 200, 1000), Vec::<String>::new());
        assert_eq!(ids(0, 50, 1000), Vec::<String>::new());
        assert_eq!(ids(0, u64::MAX, 1), vec!["newer"]);
        assert_eq!(
            storage
                .query(RecordKind::Event, 0, u64::MAX, 1000, 1)
                .unwrap()
                .len(),
            2
        );

        for limit in [0, 1001] {
            assert!(matches!(
                storage.query(RecordKind::Event, 0, u64::MAX, limit, 0),
                Err(StorageError::InvalidRecord)
            ));
        }

        assert!(matches!(
            storage.append(record("a", RecordKind::Event, 300, "{}")),
            Err(StorageError::InvalidRecord)
        ));
        assert!(matches!(
            storage.append(record(
                "future",
                RecordKind::Event,
                now_ms() + records::MAX_FUTURE_MS + 60_000,
                "{}"
            )),
            Err(StorageError::InvalidRecord)
        ));
        assert!(matches!(
            storage.update(record("missing", RecordKind::Event, 1, "{}")),
            Err(StorageError::InvalidRecord)
        ));
    }

    /// Slow on purpose; run with `cargo test -- --ignored`.
    #[test]
    #[ignore = "performance: 100k events"]
    fn a_hundred_thousand_events_stay_fast() {
        let dir = TempDir::new("perf");
        let storage = Storage::open(dir.db(), SECRET.to_vec()).unwrap();
        let now = now_ms();
        let started = std::time::Instant::now();
        for i in 0..100_000u64 {
            storage
                .append(record(
                    &format!("id-{i}"),
                    RecordKind::Event,
                    now.saturating_sub(i),
                    "{}",
                ))
                .unwrap();
        }
        let average = started.elapsed() / 100_000;
        assert!(
            average < std::time::Duration::from_millis(5),
            "average append {average:?}"
        );
        let report_started = std::time::Instant::now();
        let report = storage
            .report(now.saturating_sub(30 * 86_400_000), now + 1)
            .unwrap();
        assert_eq!(
            report
                .counts
                .iter()
                .find(|count| count.kind == RecordKind::Event)
                .unwrap()
                .count,
            100_000
        );
        assert!(
            report_started.elapsed() < std::time::Duration::from_secs(2),
            "report {:?}",
            report_started.elapsed()
        );
    }
}
