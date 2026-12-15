//! The shared core stores records durably and writes no JSON state files.

use opg_core::{RecordInput, RecordKind, Storage};
use std::time::{SystemTime, UNIX_EPOCH};

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|since| since.as_millis() as u64)
        .unwrap_or(0)
}

#[test]
fn records_written_through_storage_survive_a_reopen_and_write_no_json() {
    let dir = std::env::temp_dir().join(format!(
        "opg-storage-integration-{}-{}",
        std::process::id(),
        now_ms()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let db = dir.join("state.db").to_string_lossy().into_owned();
    let secret = vec![7u8; 32];
    {
        let storage = Storage::open(db.clone(), secret.clone()).unwrap();
        storage
            .append(RecordInput {
                id: "a".into(),
                kind: RecordKind::Event,
                device_id: "local".into(),
                occurred_at_ms: now_ms(),
                payload_json: r#"{"x":1}"#.into(),
            })
            .unwrap();
    }
    let again = Storage::open(db, secret).unwrap();
    let rows = again
        .query(RecordKind::Event, 0, u64::MAX, 1000, 0)
        .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].payload_json, r#"{"x":1}"#);

    let json_files: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".json"))
        .collect();
    assert!(json_files.is_empty(), "{json_files:?}");
    let _ = std::fs::remove_dir_all(&dir);
}
