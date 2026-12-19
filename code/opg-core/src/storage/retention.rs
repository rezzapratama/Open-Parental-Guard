//! Retention windows and purging old records.

use rusqlite::{params, Connection, OptionalExtension};

use super::records::{RecordKind, StorageError};
use super::to_i64;

pub const DEFAULT_DAYS: u32 = 30;
pub const LOCATION_DAYS: u32 = 7;
pub const MIN_DAYS: u32 = 1;
pub const MAX_DAYS: u32 = 90;
const DAY_MS: u64 = 86_400_000;
const META_PREFIX: &str = "retention_days:";

pub fn default_days(kind: RecordKind) -> u32 {
    match kind {
        RecordKind::Location => LOCATION_DAYS,
        _ => DEFAULT_DAYS,
    }
}

fn meta_key(kind: RecordKind) -> String {
    format!("{META_PREFIX}{}", kind.as_str())
}

/// The configured window, or the default. A damaged value is an error, never
/// a silent extension of how long data is kept.
pub fn days(conn: &Connection, kind: RecordKind) -> Result<u32, StorageError> {
    let stored: Option<Vec<u8>> = conn
        .query_row(
            "SELECT value FROM meta WHERE key = ?1",
            [meta_key(kind)],
            |row| row.get(0),
        )
        .optional()
        .map_err(|_| StorageError::Io)?;
    match stored {
        None => Ok(default_days(kind)),
        Some(bytes) if bytes.len() == 4 => {
            let days = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
            if (MIN_DAYS..=MAX_DAYS).contains(&days) {
                Ok(days)
            } else {
                Err(StorageError::Io)
            }
        }
        Some(_) => Err(StorageError::Io),
    }
}

pub fn set_days(conn: &Connection, kind: RecordKind, days: u32) -> Result<(), StorageError> {
    if !(MIN_DAYS..=MAX_DAYS).contains(&days) {
        return Err(StorageError::InvalidRecord);
    }
    conn.execute(
        "INSERT INTO meta(key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![meta_key(kind), days.to_be_bytes().to_vec()],
    )
    .map_err(|_| StorageError::Io)?;
    Ok(())
}

/// Deletes records older than each kind's window. Idempotent; returns rows removed.
pub fn prune(conn: &mut Connection, now_ms: u64) -> Result<u64, StorageError> {
    let windows = RecordKind::ALL
        .into_iter()
        .map(|kind| days(conn, kind).map(|days| (kind, days)))
        .collect::<Result<Vec<_>, _>>()?;
    let tx = conn.transaction().map_err(|_| StorageError::Io)?;
    let mut removed = 0u64;
    for (kind, days) in windows {
        let cutoff = now_ms.saturating_sub((days as u64).saturating_mul(DAY_MS));
        removed += tx
            .execute(
                "DELETE FROM records WHERE kind = ?1 AND occurred_at_ms < ?2",
                params![kind.as_str(), to_i64(cutoff)],
            )
            .map_err(|_| StorageError::Io)? as u64;
    }
    tx.commit().map_err(|_| StorageError::Io)?;
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::tests::TempDir;
    use crate::storage::{RecordInput, Storage};

    const SECRET: [u8; 16] = [3u8; 16];

    fn open(dir: &TempDir) -> std::sync::Arc<Storage> {
        Storage::open(dir.db(), SECRET.to_vec()).unwrap()
    }

    fn store(storage: &Storage, id: &str, kind: RecordKind, at: u64) {
        storage
            .append(RecordInput {
                id: id.into(),
                kind,
                device_id: "dev".into(),
                occurred_at_ms: at,
                payload_json: "{}".into(),
            })
            .unwrap();
    }

    fn ids(storage: &Storage, kind: RecordKind) -> Vec<String> {
        storage
            .query(kind, 0, u64::MAX, 1000, 0)
            .unwrap()
            .into_iter()
            .map(|row| row.id)
            .collect()
    }

    #[test]
    fn the_boundary_stays_and_one_millisecond_below_it_goes() {
        let dir = TempDir::new("retention-boundary");
        let storage = open(&dir);
        let now = 10_000_000_000u64;
        let day = DAY_MS;
        store(&storage, "below", RecordKind::Event, now - 30 * day - 1);
        store(&storage, "exact", RecordKind::Event, now - 30 * day);
        store(&storage, "above", RecordKind::Event, now - 30 * day + 1);
        assert_eq!(storage.prune(now).unwrap(), 1);
        assert_eq!(ids(&storage, RecordKind::Event), vec!["above", "exact"]);
        assert_eq!(storage.prune(now).unwrap(), 0);
    }

    #[test]
    fn location_keeps_seven_days_and_others_thirty() {
        let dir = TempDir::new("retention-location");
        let storage = open(&dir);
        let now = 10_000_000_000u64;
        store(&storage, "old-loc", RecordKind::Location, now - 8 * DAY_MS);
        store(&storage, "new-loc", RecordKind::Location, now - 6 * DAY_MS);
        store(&storage, "old-event", RecordKind::Event, now - 8 * DAY_MS);
        assert_eq!(storage.retention_days(RecordKind::Location).unwrap(), 7);
        assert_eq!(storage.prune(now).unwrap(), 1);
        assert_eq!(ids(&storage, RecordKind::Location), vec!["new-loc"]);
        assert_eq!(ids(&storage, RecordKind::Event), vec!["old-event"]);
    }

    #[test]
    fn only_one_to_ninety_days_can_be_set() {
        let dir = TempDir::new("retention-config");
        let storage = open(&dir);
        for bad in [0, 91] {
            assert!(matches!(
                storage.set_retention_days(RecordKind::Event, bad),
                Err(StorageError::InvalidRecord)
            ));
        }
        for good in [1, 90] {
            storage.set_retention_days(RecordKind::Event, good).unwrap();
            assert_eq!(storage.retention_days(RecordKind::Event).unwrap(), good);
        }
        assert_eq!(storage.retention_days(RecordKind::Domain).unwrap(), 30);
    }

    #[test]
    fn prune_leaves_meta_pairing_and_export_files_alone() {
        let dir = TempDir::new("retention-untouched");
        let storage = open(&dir);
        let export = dir.dir().join("data.opgex");
        std::fs::write(&export, b"OPGEX1").unwrap();
        storage.set_retention_days(RecordKind::Event, 10).unwrap();
        store(&storage, "old", RecordKind::Event, 1);
        assert_eq!(storage.prune(10_000_000_000).unwrap(), 1);
        assert_eq!(storage.retention_days(RecordKind::Event).unwrap(), 10);
        assert!(export.exists());
        storage.close_connection();
        open(&dir); // meta and schema survive a prune
    }

    #[test]
    fn open_keeps_records_until_prune_is_called() {
        let dir = TempDir::new("retention-open");
        let now = super::super::now_ms();
        {
            let storage = open(&dir);
            store(&storage, "old", RecordKind::Event, now - 31 * DAY_MS);
            store(&storage, "fresh", RecordKind::Event, now - DAY_MS);
        }
        let storage = open(&dir);
        assert_eq!(ids(&storage, RecordKind::Event), vec!["fresh", "old"]);
        assert_eq!(storage.prune(now).unwrap(), 1);
        assert_eq!(ids(&storage, RecordKind::Event), vec!["fresh"]);
    }

    #[test]
    fn new_kinds_default_to_thirty_days() {
        let dir = TempDir::new("retention-new-kinds");
        let storage = open(&dir);
        for kind in [
            RecordKind::CommunicationRecord,
            RecordKind::ChatEvidence,
            RecordKind::RemoteSession,
            RecordKind::LocationHistory,
        ] {
            assert_eq!(storage.retention_days(kind).unwrap(), 30);
        }
        assert_eq!(storage.retention_days(RecordKind::Location).unwrap(), 7);
    }

    #[test]
    fn location_history_prunes_at_thirty_days() {
        let dir = TempDir::new("retention-location-history");
        let storage = open(&dir);
        let now = 10_000_000_000u64;
        store(
            &storage,
            "old",
            RecordKind::LocationHistory,
            now - 31 * DAY_MS,
        );
        store(
            &storage,
            "fresh",
            RecordKind::LocationHistory,
            now - 29 * DAY_MS,
        );
        assert_eq!(storage.prune(now).unwrap(), 1);
        assert_eq!(ids(&storage, RecordKind::LocationHistory), vec!["fresh"]);
    }
}
