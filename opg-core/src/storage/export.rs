//! Versioned JSONL export and import.
//!
//! The file is `OPGEX1\n`, one JSON header line, then one XChaCha20-Poly1305
//! ciphertext of the JSONL records. The header line itself is the AAD, so
//! changing any parameter breaks decryption.

use std::io::Write;
use std::path::Path;

use argon2::{Algorithm, Argon2, Params, Version};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use chacha20poly1305::{
    aead::{Aead, Payload},
    KeyInit, XChaCha20Poly1305, XNonce,
};
use rand::{rngs::OsRng, RngCore};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use super::records::{Record, StorageError};

const MAGIC: &[u8] = b"OPGEX1\n";
const VERSION: u32 = 1;
const KDF: &str = "argon2id";
const M_COST: u32 = 65_536;
const T_COST: u32 = 3;
const P_COST: u32 = 1;
const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 24;
pub const MIN_PASSPHRASE_CHARS: usize = 8;

#[derive(Debug, Serialize, Deserialize)]
struct Header {
    version: u32,
    kdf: String,
    salt: String,
    m_cost: u32,
    t_cost: u32,
    p: u32,
    nonce: String,
}

fn derive_key(passphrase: &str, salt: &[u8]) -> Result<Zeroizing<[u8; 32]>, StorageError> {
    let params =
        Params::new(M_COST, T_COST, P_COST, Some(32)).map_err(|_| StorageError::InvalidExport)?;
    let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut key = Zeroizing::new([0u8; 32]);
    argon
        .hash_password_into(passphrase.as_bytes(), salt, &mut key[..])
        .map_err(|_| StorageError::InvalidExport)?;
    Ok(key)
}

fn short(passphrase: &str) -> bool {
    passphrase.chars().count() < MIN_PASSPHRASE_CHARS
}

/// Writes one encrypted backup. Records are sorted by kind, time, id.
pub fn write(path: &Path, records: &[Record], passphrase: &str) -> Result<(), StorageError> {
    if short(passphrase) {
        return Err(StorageError::InvalidExport);
    }
    let mut rows = records.to_vec();
    rows.sort_by(|a, b| {
        (a.kind.as_str(), a.occurred_at_ms, a.id.as_str()).cmp(&(
            b.kind.as_str(),
            b.occurred_at_ms,
            b.id.as_str(),
        ))
    });
    let mut plaintext = Vec::new();
    for row in &rows {
        serde_json::to_writer(&mut plaintext, row).map_err(|_| StorageError::InvalidExport)?;
        plaintext.push(b'\n');
    }

    let mut salt = [0u8; SALT_LEN];
    OsRng.fill_bytes(&mut salt);
    let mut nonce = [0u8; NONCE_LEN];
    OsRng.fill_bytes(&mut nonce);
    let header = Header {
        version: VERSION,
        kdf: KDF.into(),
        salt: STANDARD.encode(salt),
        m_cost: M_COST,
        t_cost: T_COST,
        p: P_COST,
        nonce: STANDARD.encode(nonce),
    };
    let header_line = serde_json::to_string(&header).map_err(|_| StorageError::InvalidExport)?;

    let key = derive_key(passphrase, &salt)?;
    let cipher =
        XChaCha20Poly1305::new_from_slice(&key[..]).map_err(|_| StorageError::InvalidExport)?;
    let ciphertext = cipher
        .encrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: &plaintext,
                aad: header_line.as_bytes(),
            },
        )
        .map_err(|_| StorageError::InvalidExport)?;

    let mut file = Vec::with_capacity(MAGIC.len() + header_line.len() + 1 + ciphertext.len());
    file.extend_from_slice(MAGIC);
    file.extend_from_slice(header_line.as_bytes());
    file.push(b'\n');
    file.extend_from_slice(&ciphertext);
    write_atomic(path, &file)
}

/// Reads and validates every record before returning any.
pub fn read(path: &Path, passphrase: &str) -> Result<Vec<Record>, StorageError> {
    if short(passphrase) {
        return Err(StorageError::InvalidExport);
    }
    let bytes = std::fs::read(path).map_err(|_| StorageError::Io)?;
    let rest = bytes
        .strip_prefix(MAGIC)
        .ok_or(StorageError::InvalidExport)?;
    let split = rest
        .iter()
        .position(|byte| *byte == b'\n')
        .ok_or(StorageError::InvalidExport)?;
    let header_line = &rest[..split];
    let ciphertext = &rest[split + 1..];

    let header: Header =
        serde_json::from_slice(header_line).map_err(|_| StorageError::InvalidExport)?;
    if header.version != VERSION
        || header.kdf != KDF
        || header.m_cost != M_COST
        || header.t_cost != T_COST
        || header.p != P_COST
    {
        return Err(StorageError::InvalidExport);
    }
    let salt = STANDARD
        .decode(&header.salt)
        .map_err(|_| StorageError::InvalidExport)?;
    if !(8..=64).contains(&salt.len()) {
        return Err(StorageError::InvalidExport);
    }
    let nonce = STANDARD
        .decode(&header.nonce)
        .map_err(|_| StorageError::InvalidExport)?;
    if nonce.len() != NONCE_LEN {
        return Err(StorageError::InvalidExport);
    }

    let key = derive_key(passphrase, &salt)?;
    let cipher =
        XChaCha20Poly1305::new_from_slice(&key[..]).map_err(|_| StorageError::InvalidExport)?;
    let plaintext = cipher
        .decrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: ciphertext,
                aad: header_line,
            },
        )
        .map_err(|_| StorageError::KeyInvalid)?;
    let text =
        Zeroizing::new(String::from_utf8(plaintext).map_err(|_| StorageError::InvalidExport)?);

    let now = super::now_ms();
    let mut records = Vec::new();
    let mut seen = std::collections::HashMap::new();
    for line in text.lines().filter(|line| !line.is_empty()) {
        let record: Record = serde_json::from_str(line).map_err(|_| StorageError::InvalidExport)?;
        record.as_input().validate(now)?;
        match seen.get(&record.id) {
            Some(previous) if *previous != record => return Err(StorageError::InvalidExport),
            Some(_) => continue,
            None => {
                seen.insert(record.id.clone(), record.clone());
                records.push(record);
            }
        }
    }
    Ok(records)
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), StorageError> {
    let name = path.file_name().ok_or(StorageError::InvalidPath)?;
    let tmp = path.with_file_name(format!(
        ".{}.tmp-{}",
        name.to_string_lossy(),
        rand::random::<u64>()
    ));
    let result = (|| -> std::io::Result<()> {
        let mut file = std::fs::File::create(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
        return Err(StorageError::Io);
    }
    #[cfg(unix)]
    if let Some(dir) = path.parent().filter(|dir| !dir.as_os_str().is_empty()) {
        let _ = std::fs::File::open(dir).and_then(|dir| dir.sync_all());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::tests::TempDir;
    use crate::storage::{RecordInput, RecordKind, Storage};

    const PHRASE: &str = "correct horse battery";

    fn record(id: &str, kind: RecordKind, at: u64) -> Record {
        Record {
            id: id.into(),
            kind,
            device_id: "dev".into(),
            occurred_at_ms: at,
            payload_json: r#"{"n":1}"#.into(),
        }
    }

    fn file(dir: &TempDir) -> std::path::PathBuf {
        dir.dir().join("backup.opgx")
    }

    #[test]
    fn a_file_round_trips_every_kind() {
        let dir = TempDir::new("export-roundtrip");
        let path = file(&dir);
        let records: Vec<Record> = RecordKind::ALL
            .into_iter()
            .enumerate()
            .map(|(i, kind)| record(&format!("id-{i}"), kind, i as u64))
            .collect();
        write(&path, &records, PHRASE).unwrap();
        let read_back = read(&path, PHRASE).unwrap();
        let mut expected = records;
        expected.sort_by(|a, b| {
            (a.kind.as_str(), a.occurred_at_ms, a.id.as_str()).cmp(&(
                b.kind.as_str(),
                b.occurred_at_ms,
                b.id.as_str(),
            ))
        });
        assert_eq!(read_back, expected);
    }

    #[test]
    fn the_wrong_passphrase_fails() {
        let dir = TempDir::new("export-wrong-phrase");
        let path = file(&dir);
        write(&path, &[record("a", RecordKind::Event, 1)], PHRASE).unwrap();
        assert!(matches!(
            read(&path, "wrong horse battery"),
            Err(StorageError::KeyInvalid)
        ));
    }

    #[test]
    fn a_short_passphrase_is_refused_on_both_sides() {
        let dir = TempDir::new("export-short-phrase");
        let path = file(&dir);
        assert!(matches!(
            write(&path, &[], "short"),
            Err(StorageError::InvalidExport)
        ));
        std::fs::write(&path, MAGIC).unwrap();
        assert!(matches!(
            read(&path, "short"),
            Err(StorageError::InvalidExport)
        ));
    }

    #[test]
    fn a_damaged_file_fails() {
        let dir = TempDir::new("export-damaged");
        let path = file(&dir);
        write(&path, &[record("a", RecordKind::Event, 1)], PHRASE).unwrap();
        let good = std::fs::read(&path).unwrap();

        let mut bad_magic = good.clone();
        bad_magic[0] = b'X';
        std::fs::write(&path, &bad_magic).unwrap();
        assert!(matches!(
            read(&path, PHRASE),
            Err(StorageError::InvalidExport)
        ));

        let mut bad_cipher = good;
        let last = bad_cipher.len() - 1;
        bad_cipher[last] ^= 0xFF;
        std::fs::write(&path, &bad_cipher).unwrap();
        assert!(matches!(read(&path, PHRASE), Err(StorageError::KeyInvalid)));
    }

    #[test]
    fn an_unsupported_version_is_refused() {
        let dir = TempDir::new("export-version");
        let path = file(&dir);
        let header = r#"{"version":2,"kdf":"argon2id","salt":"AAAA","m_cost":65536,"t_cost":3,"p":1,"nonce":"AAAA"}"#;
        let mut bytes = MAGIC.to_vec();
        bytes.extend_from_slice(header.as_bytes());
        bytes.push(b'\n');
        bytes.extend_from_slice(b"junk");
        std::fs::write(&path, bytes).unwrap();
        assert!(matches!(
            read(&path, PHRASE),
            Err(StorageError::InvalidExport)
        ));
    }

    #[test]
    fn importing_twice_inserts_once_and_reports_conflicts() {
        let dir = TempDir::new("import-merge");
        let path = file(&dir);
        write(&path, &[record("a", RecordKind::Event, 1)], PHRASE).unwrap();
        let storage = Storage::open(dir.db(), vec![3u8; 16]).unwrap();
        let import = || storage.import(path.to_string_lossy().into_owned(), PHRASE.into());

        let first = import().unwrap();
        assert_eq!(
            (first.inserted, first.skipped, first.conflicts.len()),
            (1, 0, 0)
        );
        let second = import().unwrap();
        assert_eq!(
            (second.inserted, second.skipped, second.conflicts.len()),
            (0, 1, 0)
        );

        storage
            .update(RecordInput {
                id: "a".into(),
                kind: RecordKind::Event,
                device_id: "dev".into(),
                occurred_at_ms: 2,
                payload_json: "{}".into(),
            })
            .unwrap();
        let third = import().unwrap();
        assert_eq!(third.conflicts, vec!["a"]);
    }

    #[test]
    fn a_failed_import_changes_nothing() {
        let dir = TempDir::new("import-rollback");
        let path = file(&dir);
        let mut records = vec![record("a", RecordKind::Event, 1)];
        write(&path, &records, PHRASE).unwrap();
        records.push(record("bad", RecordKind::Event, 1));
        // A second record with a forbidden key makes the whole file invalid on read.
        records[1].payload_json = r#"{"message":"secret"}"#.into();
        write(&path, &records, PHRASE).unwrap();
        let storage = Storage::open(dir.db(), vec![3u8; 16]).unwrap();
        assert!(storage
            .import(path.to_string_lossy().into_owned(), PHRASE.into())
            .is_err());
        assert!(storage
            .query(RecordKind::Event, 0, u64::MAX, 1000, 0)
            .unwrap()
            .is_empty());
    }

    #[test]
    fn the_production_code_opens_no_network() {
        let source = include_str!("export.rs");
        let production = source.split("#[cfg(test)]").next().unwrap();
        for needle in [
            "TcpStream",
            "UdpSocket",
            "reqwest",
            "hyper",
            "http://",
            "https://",
        ] {
            assert!(!production.contains(needle), "network token {needle}");
        }
    }
}
