//! Framing wire length-prefixed untuk stream (TCP): `u32` big-endian panjang ||
//! payload. Murni & tanpa I/O — transport (opg-net) yang membaca/menulis byte.
//! Juga memuat envelope batch sinkronisasi beserta batasnya (kontrak sync-wire).

use serde::{Deserialize, Serialize};

use crate::storage::records::{RecordInput, RecordKind};

/// Batas 1 frame (payload). Melindungi dari header panjang mustahil/penyerang.
pub const MAX_FRAME: usize = 16 * 1024 * 1024;

/// Versi envelope sinkronisasi yang didukung.
pub const SYNC_VERSION: u32 = 1;

/// Batas jumlah record dalam satu batch sinkronisasi.
pub const MAX_BATCH_RECORDS: usize = 500;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum WireError {
    #[error("frame melebihi batas {MAX_FRAME} byte")]
    TooLarge,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum SyncError {
    #[error("versi sinkronisasi tidak didukung")]
    UnsupportedVersion,
    #[error("batch melebihi {MAX_BATCH_RECORDS} record")]
    TooManyRecords,
    #[error("record sinkronisasi tidak valid")]
    InvalidRecord,
}

/// Satu record dalam batch sinkronisasi. Payload adalah JSON yang sudah
/// divalidasi terhadap `RecordKind`-nya dan dibatasi 64 KB.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncRecord {
    pub id: String,
    pub kind: RecordKind,
    pub child_id: String,
    pub occurred_at_ms: u64,
    pub payload_json: String,
}

/// Envelope batch sinkronisasi. Versi lain ditolak utuh, bukan diproses sebagian.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncBatch {
    pub v: u32,
    pub batch_id: String,
    pub records: Vec<SyncRecord>,
}

impl SyncBatch {
    /// Validasi envelope sebelum diproses. Idempoten dan tanpa efek samping.
    pub fn validate(&self) -> Result<(), SyncError> {
        if self.v != SYNC_VERSION {
            return Err(SyncError::UnsupportedVersion);
        }
        if self.records.len() > MAX_BATCH_RECORDS {
            return Err(SyncError::TooManyRecords);
        }
        for record in &self.records {
            if record.id.is_empty()
                || record.child_id.is_empty()
                || record.payload_json.len() > RecordInput::MAX_PAYLOAD_BYTES
                || serde_json::from_str::<serde_json::Value>(&record.payload_json).is_err()
            {
                return Err(SyncError::InvalidRecord);
            }
        }
        Ok(())
    }
}

/// Bungkus `payload` jadi satu frame. Tolak payload > `MAX_FRAME`.
pub fn encode_frame(payload: &[u8]) -> Result<Vec<u8>, WireError> {
    if payload.len() > MAX_FRAME {
        return Err(WireError::TooLarge);
    }
    let mut out = Vec::with_capacity(4 + payload.len());
    out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    out.extend_from_slice(payload);
    Ok(out)
}

/// Coba ambil satu frame dari depan `buf`.
/// - `Ok(Some((consumed, payload)))`: satu frame penuh ada; `consumed` byte terpakai.
/// - `Ok(None)`: byte belum cukup — panggil lagi setelah membaca lebih banyak.
/// - `Err(TooLarge)`: header menyebut panjang di atas `MAX_FRAME`.
pub fn decode_frame(buf: &[u8]) -> Result<Option<(usize, Vec<u8>)>, WireError> {
    if buf.len() < 4 {
        return Ok(None);
    }
    let len = u32::from_be_bytes(buf[0..4].try_into().expect("4 byte")) as usize;
    if len > MAX_FRAME {
        return Err(WireError::TooLarge);
    }
    let total = 4 + len;
    if buf.len() < total {
        return Ok(None);
    }
    Ok(Some((total, buf[4..total].to_vec())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let frame = encode_frame(b"halo").unwrap();
        let (consumed, payload) = decode_frame(&frame).unwrap().unwrap();
        assert_eq!(consumed, frame.len());
        assert_eq!(payload, b"halo");
    }

    #[test]
    fn payload_kosong_roundtrip() {
        let frame = encode_frame(b"").unwrap();
        let (consumed, payload) = decode_frame(&frame).unwrap().unwrap();
        assert_eq!(consumed, 4);
        assert_eq!(payload, b"");
    }

    #[test]
    fn byte_belum_cukup_none() {
        let frame = encode_frame(b"halo").unwrap();
        // hanya header
        assert_eq!(decode_frame(&frame[0..4]).unwrap(), None);
        // header + setengah payload
        assert_eq!(decode_frame(&frame[0..6]).unwrap(), None);
        // kurang dari header
        assert_eq!(decode_frame(&frame[0..2]).unwrap(), None);
    }

    #[test]
    fn dua_frame_beruntun() {
        let mut buf = encode_frame(b"satu").unwrap();
        buf.extend(encode_frame(b"dua").unwrap());
        let (c1, p1) = decode_frame(&buf).unwrap().unwrap();
        assert_eq!(p1, b"satu");
        let (c2, p2) = decode_frame(&buf[c1..]).unwrap().unwrap();
        assert_eq!(p2, b"dua");
        assert_eq!(c1 + c2, buf.len());
    }

    #[test]
    fn header_panjang_mustahil_ditolak() {
        // header menyebut MAX_FRAME+1, payload (palsu) tak perlu ada.
        let mut buf = ((MAX_FRAME as u32) + 1).to_be_bytes().to_vec();
        buf.extend_from_slice(b"x");
        assert_eq!(decode_frame(&buf), Err(WireError::TooLarge));
    }

    #[test]
    fn encode_terlalu_besar_ditolak() {
        // tak alokasikan MAX_FRAME+1 byte nyata; cukup uji batasnya lewat vek kecil-dummy?
        // encode butuh slice nyata; pakai Vec sepanjang MAX_FRAME+1 hanya di test ini.
        let big = vec![0u8; MAX_FRAME + 1];
        assert_eq!(encode_frame(&big), Err(WireError::TooLarge));
    }

    fn record(id: &str) -> SyncRecord {
        SyncRecord {
            id: id.into(),
            kind: RecordKind::BlockedEvent,
            child_id: "anak".into(),
            occurred_at_ms: 1,
            payload_json: "{}".into(),
        }
    }

    fn batch(records: Vec<SyncRecord>, v: u32) -> SyncBatch {
        SyncBatch {
            v,
            batch_id: "b1".into(),
            records,
        }
    }

    #[test]
    fn sync_batch_valid_lolos() {
        assert_eq!(batch(vec![record("a")], SYNC_VERSION).validate(), Ok(()));
    }

    #[test]
    fn sync_batch_versi_lain_ditolak_utuh() {
        assert_eq!(
            batch(vec![record("a")], SYNC_VERSION + 1).validate(),
            Err(SyncError::UnsupportedVersion)
        );
    }

    #[test]
    fn sync_batch_maksimal_500_record() {
        let ok = (0..MAX_BATCH_RECORDS)
            .map(|i| record(&i.to_string()))
            .collect();
        assert_eq!(batch(ok, SYNC_VERSION).validate(), Ok(()));
        let too_many = (0..=MAX_BATCH_RECORDS)
            .map(|i| record(&i.to_string()))
            .collect();
        assert_eq!(
            batch(too_many, SYNC_VERSION).validate(),
            Err(SyncError::TooManyRecords)
        );
    }

    #[test]
    fn sync_record_rusak_ditolak() {
        let mut bad = record("a");
        bad.payload_json = "bukan json".into();
        assert_eq!(
            batch(vec![bad], SYNC_VERSION).validate(),
            Err(SyncError::InvalidRecord)
        );

        let mut big = record("b");
        big.payload_json = format!("\"{}\"", "x".repeat(RecordInput::MAX_PAYLOAD_BYTES));
        assert_eq!(
            batch(vec![big], SYNC_VERSION).validate(),
            Err(SyncError::InvalidRecord)
        );

        let mut no_id = record("c");
        no_id.id.clear();
        assert_eq!(
            batch(vec![no_id], SYNC_VERSION).validate(),
            Err(SyncError::InvalidRecord)
        );
    }

    #[test]
    fn sync_batch_roundtrip_json() {
        let original = batch(vec![record("a"), record("b")], SYNC_VERSION);
        let encoded = serde_json::to_string(&original).unwrap();
        let decoded: SyncBatch = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, original);
        assert_eq!(decoded.validate(), Ok(()));
    }
}
