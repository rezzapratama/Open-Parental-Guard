//! One-time migration from the old JSONL files at startup.

use std::path::Path;

use rusqlite::OptionalExtension;

use super::records::{MigrationReport, RecordInput, RecordKind, StorageError};
use super::Storage;

pub const MARKER: &str = "legacy_migrated_v1";

/// Every old dashboard file and the kind its content becomes. Anything else in
/// the directory (including Android's rules_cache) is left alone.
pub const SOURCES: [(&str, RecordKind); 13] = [
    ("rules.json", RecordKind::Event),
    ("blocked-domains.json", RecordKind::Event),
    ("time-limits.json", RecordKind::Event),
    ("downtime.json", RecordKind::Event),
    ("always-allowed.json", RecordKind::Event),
    ("call-rules.json", RecordKind::Event),
    ("capabilities.json", RecordKind::Event),
    ("weekly-usage.json", RecordKind::Report),
    ("zones.json", RecordKind::Event),
    ("geofence-events.json", RecordKind::Event),
    ("comms.json", RecordKind::Event),
    ("keywords.json", RecordKind::Event),
    ("keyword-alerts.json", RecordKind::Keyword),
];

/// Moves every readable source into the store, then renames it to
/// `<name>.migrated`. One transaction covers all records and the marker, so a
/// failure leaves every source in place. A corrupt file is skipped and kept.
pub fn run(storage: &Storage, dir: &Path, now_ms: u64) -> Result<MigrationReport, StorageError> {
    let mut report = MigrationReport {
        migrated: 0,
        skipped: 0,
        files: Vec::new(),
    };
    let mut guard = storage.lock();
    let conn = guard.as_mut().ok_or(StorageError::Io)?;
    let done: Option<i64> = conn
        .query_row("SELECT 1 FROM meta WHERE key = ?1", [MARKER], |row| {
            row.get(0)
        })
        .optional()
        .map_err(|_| StorageError::Io)?;
    if done.is_some() {
        return Ok(report);
    }

    let mut pending = Vec::new();
    for (name, kind) in SOURCES {
        let path = dir.join(name);
        if !path.exists() {
            continue;
        }
        match build_record(&path, name, kind, now_ms) {
            Ok(record) => pending.push((name.to_string(), record)),
            Err(_) => {
                eprintln!("legacy file {name} could not be migrated");
                report.skipped += 1;
            }
        }
    }

    let tx = conn.transaction().map_err(|_| StorageError::Io)?;
    for (_, record) in &pending {
        let (nonce, payload) = storage.seal(record)?;
        tx.execute(
            "INSERT INTO records (id, kind, device_id, occurred_at_ms, nonce, payload)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            rusqlite::params![
                record.id,
                record.kind.as_str(),
                record.device_id,
                super::to_i64(record.occurred_at_ms),
                nonce.to_vec(),
                payload
            ],
        )
        .map_err(|_| StorageError::Io)?;
    }
    // A skipped file must be retried on the next open, so only a clean run marks done.
    if report.skipped == 0 {
        tx.execute(
            "INSERT INTO meta(key, value) VALUES (?1, ?2)",
            rusqlite::params![MARKER, [1u8]],
        )
        .map_err(|_| StorageError::Io)?;
    }
    tx.commit().map_err(|_| StorageError::Io)?;
    drop(guard);

    for (name, _) in pending {
        let path = dir.join(&name);
        let renamed = dir.join(format!("{name}.migrated"));
        if let Err(e) = std::fs::rename(&path, &renamed) {
            eprintln!("could not rename {name}: {e}");
        }
        report.files.push(name);
        report.migrated += 1;
    }
    Ok(report)
}

fn build_record(
    path: &Path,
    name: &str,
    kind: RecordKind,
    now_ms: u64,
) -> Result<RecordInput, StorageError> {
    let text = std::fs::read_to_string(path).map_err(|_| StorageError::InvalidRecord)?;
    let value: serde_json::Value =
        serde_json::from_str(&text).map_err(|_| StorageError::InvalidRecord)?;
    let payload_json = serde_json::to_string(&serde_json::json!({
        "source": name,
        "value": value,
    }))
    .map_err(|_| StorageError::InvalidRecord)?;
    let record = RecordInput {
        id: format!("legacy-v1:{name}"),
        kind,
        device_id: "legacy".into(),
        occurred_at_ms: now_ms,
        payload_json,
    };
    record.validate(now_ms)?;
    Ok(record)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::tests::TempDir;

    const SECRET: [u8; 16] = [3u8; 16];

    fn write_sources(dir: &TempDir, skip: &[&str]) {
        for (name, _) in SOURCES {
            if skip.contains(&name) {
                continue;
            }
            std::fs::write(dir.dir().join(name), r#"["a","b"]"#).unwrap();
        }
    }

    fn open(dir: &TempDir) -> std::sync::Arc<Storage> {
        Storage::open(dir.db(), SECRET.to_vec()).unwrap()
    }

    #[test]
    fn all_sources_migrate_and_a_second_run_does_nothing() {
        let dir = TempDir::new("migrate-all");
        write_sources(&dir, &[]);
        let storage = open(&dir);
        let first = storage
            .migrate_legacy_json(dir.dir().to_string_lossy().into_owned())
            .unwrap();
        assert_eq!((first.migrated, first.skipped), (13, 0));
        assert_eq!(first.files.len(), 13);
        for (name, _) in SOURCES {
            assert!(dir.dir().join(format!("{name}.migrated")).exists());
            assert!(!dir.dir().join(name).exists());
        }
        assert_eq!(
            storage
                .query(RecordKind::Event, 0, u64::MAX, 1000, 0)
                .unwrap()
                .len(),
            11
        );
        assert_eq!(
            storage
                .query(RecordKind::Report, 0, u64::MAX, 1000, 0)
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            storage
                .query(RecordKind::Keyword, 0, u64::MAX, 1000, 0)
                .unwrap()
                .len(),
            1
        );

        let second = storage
            .migrate_legacy_json(dir.dir().to_string_lossy().into_owned())
            .unwrap();
        assert_eq!((second.migrated, second.skipped), (0, 0));
    }

    #[test]
    fn a_broken_source_is_skipped_and_kept() {
        let dir = TempDir::new("migrate-broken");
        std::fs::write(dir.dir().join("rules.json"), r#"["a"]"#).unwrap();
        std::fs::write(dir.dir().join("blocked-domains.json"), "{not json").unwrap();
        let storage = open(&dir);
        let report = storage
            .migrate_legacy_json(dir.dir().to_string_lossy().into_owned())
            .unwrap();
        assert_eq!((report.migrated, report.skipped), (1, 1));
        assert_eq!(report.files, vec!["rules.json"]);
        assert!(dir.dir().join("blocked-domains.json").exists());
        assert!(dir.dir().join("rules.json.migrated").exists());
    }

    #[test]
    fn a_failure_midway_keeps_every_source() {
        let dir = TempDir::new("migrate-failure");
        std::fs::write(dir.dir().join("rules.json"), r#"["a"]"#).unwrap();
        let storage = open(&dir);
        storage
            .append(RecordInput {
                id: "legacy-v1:rules.json".into(),
                kind: RecordKind::Event,
                device_id: "dev".into(),
                occurred_at_ms: super::super::now_ms(),
                payload_json: "{}".into(),
            })
            .unwrap();
        assert!(storage
            .migrate_legacy_json(dir.dir().to_string_lossy().into_owned())
            .is_err());
        assert!(dir.dir().join("rules.json").exists());
        assert!(!dir.dir().join("rules.json.migrated").exists());
        // The marker was rolled back: the next run retries.
        let retry = storage.migrate_legacy_json(dir.dir().to_string_lossy().into_owned());
        assert!(retry.is_err());
    }

    #[test]
    fn rules_cache_is_not_migrated() {
        let dir = TempDir::new("migrate-rules-cache");
        std::fs::write(dir.dir().join("rules_cache"), r#"["a"]"#).unwrap();
        let storage = open(&dir);
        let report = storage
            .migrate_legacy_json(dir.dir().to_string_lossy().into_owned())
            .unwrap();
        assert_eq!((report.migrated, report.skipped), (0, 0));
        assert!(dir.dir().join("rules_cache").exists());
        assert!(storage
            .query(RecordKind::Event, 0, u64::MAX, 1000, 0)
            .unwrap()
            .is_empty());
    }
}
