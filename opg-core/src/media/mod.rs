//! Kontrak media overt: kamera, mikrofon, layar.
//!
//! Inti hanya memutuskan bentuk permintaan, batas ukuran/durasi, potongan
//! data, dan perakitan ulang. Shim Android memegang izin OS, indikator, dan
//! API capture. Tidak ada penyimpanan media di sini: data hanya lewat.
//!
//! Jalur langsung mengirim potongan; fallback mengirim satu snapshot.

use serde::{Deserialize, Serialize};

pub mod evidence;

/// Batas panjang id permintaan.
pub const MAX_ID_LEN: usize = 64;
/// Ukuran satu potongan data media.
pub const CHUNK_BYTES: usize = 256 * 1024;
/// Batas foto kamera (masih di bawah `MAX_FRAME` termasuk header).
pub const MAX_CAMERA_BYTES: u64 = 8 * 1024 * 1024;
/// Batas rekaman mikrofon.
pub const MAX_MIC_BYTES: u64 = 4 * 1024 * 1024;
/// Batas durasi rekaman mikrofon.
pub const MAX_MIC_MS: u64 = 60_000;
/// Batas snapshot layar.
pub const MAX_SCREEN_BYTES: u64 = 8 * 1024 * 1024;
/// Batas rekaman layar.
pub const MAX_SCREEN_MS: u64 = 30_000;

const MAGIC: &[u8; 4] = b"OPGM";
const VERSION: u8 = 1;
const HEADER: usize = 4 + 1 + 4 + 1 + 2;

/// Jenis media yang boleh diminta.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum MediaKind {
    Camera,
    Microphone,
    Screen,
}

impl MediaKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Camera => "camera",
            Self::Microphone => "microphone",
            Self::Screen => "screen",
        }
    }

    /// Tipe MIME yang diterima untuk jenis ini.
    pub fn allowed_mimes(self) -> &'static [&'static str] {
        match self {
            Self::Camera => &["image/jpeg", "image/png"],
            Self::Microphone => &["audio/mp4", "audio/opus", "audio/wav"],
            Self::Screen => &["image/jpeg", "image/png", "video/mp4"],
        }
    }
}

/// Permintaan capture dari dashboard. `snapshot_only` memaksa fallback satu
/// gambar, bukan aliran.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct MediaRequest {
    pub id: String,
    pub kind: MediaKind,
    pub max_bytes: u64,
    pub max_duration_ms: u64,
    pub snapshot_only: bool,
}

/// Batas bawaan per jenis media.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Record)]
pub struct MediaLimits {
    pub max_bytes: u64,
    pub max_duration_ms: u64,
}

impl MediaLimits {
    /// Batas untuk jenis media yang diminta. Kamera adalah foto, jadi durasi
    /// nol; mikrofon dan layar punya batas waktu.
    pub fn for_kind(kind: MediaKind) -> Self {
        match kind {
            MediaKind::Camera => Self {
                max_bytes: MAX_CAMERA_BYTES,
                max_duration_ms: 0,
            },
            MediaKind::Microphone => Self {
                max_bytes: MAX_MIC_BYTES,
                max_duration_ms: MAX_MIC_MS,
            },
            MediaKind::Screen => Self {
                max_bytes: MAX_SCREEN_BYTES,
                max_duration_ms: MAX_SCREEN_MS,
            },
        }
    }
}

/// Kesalahan kontrak media.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum MediaError {
    #[error("id permintaan tidak valid")]
    InvalidId,
    #[error("batas ukuran di luar kebijakan")]
    InvalidLimit,
    #[error("batas durasi di luar kebijakan")]
    InvalidDuration,
    #[error("tipe media tidak didukung")]
    UnsupportedMime,
    #[error("media kosong")]
    Empty,
    #[error("media melebihi batas ukuran")]
    TooLarge,
    #[error("potongan tidak valid")]
    InvalidChunk,
    #[error("urutan potongan salah")]
    OutOfOrder,
    #[error("potongan terakhir salah")]
    WrongLast,
    #[error("data belum lengkap")]
    Incomplete,
}

/// Id permintaan yang wajar: 1..=64 karakter aman.
pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_ID_LEN
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

impl MediaRequest {
    /// Periksa id, batas ukuran, dan batas durasi terhadap kebijakan jenis.
    pub fn validate(&self) -> Result<(), MediaError> {
        if !valid_id(&self.id) {
            return Err(MediaError::InvalidId);
        }
        let limits = MediaLimits::for_kind(self.kind);
        if self.max_bytes == 0 || self.max_bytes > limits.max_bytes {
            return Err(MediaError::InvalidLimit);
        }
        if self.max_duration_ms > limits.max_duration_ms {
            return Err(MediaError::InvalidDuration);
        }
        Ok(())
    }
}

/// Hasil capture dari shim: metadata plus byte mentah.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct MediaCapture {
    pub request_id: String,
    pub kind: MediaKind,
    pub mime: String,
    pub captured_at_ms: u64,
    pub data: Vec<u8>,
}

impl MediaCapture {
    /// Periksa id, jenis, MIME, isi tidak kosong, dan ukuran terhadap
    /// permintaan asalnya.
    pub fn validate(&self, request: &MediaRequest) -> Result<(), MediaError> {
        if self.request_id != request.id || self.kind != request.kind {
            return Err(MediaError::InvalidId);
        }
        if !request.kind.allowed_mimes().contains(&self.mime.as_str()) {
            return Err(MediaError::UnsupportedMime);
        }
        if self.data.is_empty() {
            return Err(MediaError::Empty);
        }
        if self.data.len() as u64 > request.max_bytes {
            return Err(MediaError::TooLarge);
        }
        Ok(())
    }
}

/// Header satu capture, dikirim sebagai frame pertama sebelum potongan data.
/// Dipakai jalur wire; tidak melewati UniFFI.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct MediaCaptureHeader {
    pub request_id: String,
    pub kind: MediaKind,
    pub mime: String,
    pub captured_at_ms: u64,
    pub total_bytes: u64,
}

impl MediaCaptureHeader {
    /// Bentuk header dari capture lengkap.
    pub fn of(capture: &MediaCapture) -> Self {
        Self {
            request_id: capture.request_id.clone(),
            kind: capture.kind,
            mime: capture.mime.clone(),
            captured_at_ms: capture.captured_at_ms,
            total_bytes: capture.data.len() as u64,
        }
    }

    /// Periksa id, MIME, isi tidak kosong, dan ukuran terhadap kebijakan jenis.
    pub fn validate(&self) -> Result<(), MediaError> {
        if !valid_id(&self.request_id) {
            return Err(MediaError::InvalidId);
        }
        if !self.kind.allowed_mimes().contains(&self.mime.as_str()) {
            return Err(MediaError::UnsupportedMime);
        }
        if self.total_bytes == 0 {
            return Err(MediaError::Empty);
        }
        if self.total_bytes > MediaLimits::for_kind(self.kind).max_bytes {
            return Err(MediaError::TooLarge);
        }
        Ok(())
    }

    /// Bentuk wire: JSON pendek. String MIME dibatasi daftar jenis.
    pub fn encode(&self) -> Result<Vec<u8>, MediaError> {
        self.validate()?;
        serde_json::to_vec(self).map_err(|_| MediaError::InvalidChunk)
    }

    /// Baca header dan tolak bentuk yang tidak lolos kebijakan.
    pub fn decode(bytes: &[u8]) -> Result<Self, MediaError> {
        let header: Self = serde_json::from_slice(bytes).map_err(|_| MediaError::InvalidChunk)?;
        header.validate()?;
        Ok(header)
    }
}

/// Satu potongan data media. `seq` mulai dari nol; `last` menandai akhir.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct MediaChunk {
    pub request_id: String,
    pub seq: u32,
    pub last: bool,
    pub data: Vec<u8>,
}

impl MediaChunk {
    /// Bentuk wire: `OPGM` | versi | seq BE | flag | id_len BE | id | data.
    pub fn encode(&self) -> Result<Vec<u8>, MediaError> {
        if !valid_id(&self.request_id) || self.data.len() > CHUNK_BYTES {
            return Err(MediaError::InvalidChunk);
        }
        let mut out = Vec::with_capacity(HEADER + self.request_id.len() + self.data.len());
        out.extend_from_slice(MAGIC);
        out.push(VERSION);
        out.extend_from_slice(&self.seq.to_be_bytes());
        out.push(u8::from(self.last));
        out.extend_from_slice(&(self.request_id.len() as u16).to_be_bytes());
        out.extend_from_slice(self.request_id.as_bytes());
        out.extend_from_slice(&self.data);
        Ok(out)
    }

    /// Baca wire dengan batas ukuran data.
    pub fn decode(bytes: &[u8], max_data: usize) -> Result<Self, MediaError> {
        if bytes.len() < HEADER || &bytes[..4] != MAGIC || bytes[4] != VERSION {
            return Err(MediaError::InvalidChunk);
        }
        let seq = u32::from_be_bytes([bytes[5], bytes[6], bytes[7], bytes[8]]);
        let last = match bytes[9] {
            0 => false,
            1 => true,
            _ => return Err(MediaError::InvalidChunk),
        };
        let id_len = u16::from_be_bytes([bytes[10], bytes[11]]) as usize;
        if id_len == 0 || bytes.len() < HEADER + id_len {
            return Err(MediaError::InvalidChunk);
        }
        let id = std::str::from_utf8(&bytes[HEADER..HEADER + id_len])
            .map_err(|_| MediaError::InvalidChunk)?;
        if !valid_id(id) {
            return Err(MediaError::InvalidId);
        }
        let data = &bytes[HEADER + id_len..];
        if data.len() > max_data {
            return Err(MediaError::TooLarge);
        }
        Ok(Self {
            request_id: id.to_string(),
            seq,
            last,
            data: data.to_vec(),
        })
    }
}

/// Pecah data menjadi potongan berurutan; potongan terakhir diberi `last`.
pub fn chunk_data(request_id: &str, data: &[u8]) -> Result<Vec<MediaChunk>, MediaError> {
    if !valid_id(request_id) {
        return Err(MediaError::InvalidId);
    }
    if data.is_empty() {
        return Err(MediaError::Empty);
    }
    let pieces: Vec<&[u8]> = data.chunks(CHUNK_BYTES).collect();
    let count = pieces.len();
    Ok(pieces
        .into_iter()
        .enumerate()
        .map(|(i, piece)| MediaChunk {
            request_id: request_id.to_string(),
            seq: i as u32,
            last: i + 1 == count,
            data: piece.to_vec(),
        })
        .collect())
}

/// Merakit potongan berurutan dengan batas total, tanpa menahan lebih dari
/// batas walau potongan yang datang berlebihan.
#[derive(Debug)]
pub struct MediaAssembler {
    request_id: String,
    max_bytes: u64,
    next_seq: u32,
    buf: Vec<u8>,
    done: bool,
}

impl MediaAssembler {
    pub fn new(request_id: &str, max_bytes: u64) -> Result<Self, MediaError> {
        if !valid_id(request_id) || max_bytes == 0 {
            return Err(MediaError::InvalidId);
        }
        Ok(Self {
            request_id: request_id.to_string(),
            max_bytes,
            next_seq: 0,
            buf: Vec::new(),
            done: false,
        })
    }

    /// Terima satu potongan. Hasil `true` saat potongan terakhir tiba; panggil
    /// `finish` setelahnya untuk data utuh.
    pub fn push(&mut self, chunk: &MediaChunk) -> Result<bool, MediaError> {
        if chunk.request_id != self.request_id || chunk.seq != self.next_seq {
            return Err(MediaError::OutOfOrder);
        }
        if self.done {
            return Err(MediaError::InvalidChunk);
        }
        let total = self.buf.len() as u64 + chunk.data.len() as u64;
        if total > self.max_bytes {
            return Err(MediaError::TooLarge);
        }
        self.buf.extend_from_slice(&chunk.data);
        self.next_seq += 1;
        self.done = chunk.last;
        Ok(self.done)
    }

    /// Data lengkap, atau `Incomplete` bila potongan terakhir belum tiba.
    pub fn finish(self) -> Result<Vec<u8>, MediaError> {
        if self.done {
            Ok(self.buf)
        } else {
            Err(MediaError::Incomplete)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(kind: MediaKind) -> MediaRequest {
        let limits = MediaLimits::for_kind(kind);
        MediaRequest {
            id: "req-1".into(),
            kind,
            max_bytes: limits.max_bytes,
            max_duration_ms: limits.max_duration_ms,
            snapshot_only: false,
        }
    }

    #[test]
    fn setiap_jenis_permintaan_bawaan_valid() {
        for kind in [MediaKind::Camera, MediaKind::Microphone, MediaKind::Screen] {
            assert_eq!(request(kind).validate(), Ok(()));
        }
    }

    #[test]
    fn id_aneh_ditolak() {
        let mut r = request(MediaKind::Camera);
        for bad in ["", "../x", "a b", &"x".repeat(MAX_ID_LEN + 1)] {
            r.id = bad.into();
            assert_eq!(r.validate(), Err(MediaError::InvalidId), "{bad:?}");
        }
    }

    #[test]
    fn batas_ukuran_dan_durasi_di_luar_kebijakan_ditolak() {
        let mut r = request(MediaKind::Microphone);
        r.max_bytes = MAX_MIC_BYTES + 1;
        assert_eq!(r.validate(), Err(MediaError::InvalidLimit));
        r.max_bytes = 0;
        assert_eq!(r.validate(), Err(MediaError::InvalidLimit));
        r.max_bytes = 1024;
        r.max_duration_ms = MAX_MIC_MS + 1;
        assert_eq!(r.validate(), Err(MediaError::InvalidDuration));
    }

    #[test]
    fn kamera_tidak_punya_durasi() {
        let mut r = request(MediaKind::Camera);
        r.max_duration_ms = 1;
        assert_eq!(r.validate(), Err(MediaError::InvalidDuration));
    }

    #[test]
    fn capture_harus_cocok_dengan_permintaan() {
        let r = request(MediaKind::Screen);
        let ok = MediaCapture {
            request_id: r.id.clone(),
            kind: MediaKind::Screen,
            mime: "image/png".into(),
            captured_at_ms: 1,
            data: vec![1, 2, 3],
        };
        assert_eq!(ok.validate(&r), Ok(()));

        let mut wrong_kind = ok.clone();
        wrong_kind.kind = MediaKind::Camera;
        assert_eq!(wrong_kind.validate(&r), Err(MediaError::InvalidId));

        let mut wrong_mime = ok.clone();
        wrong_mime.mime = "text/html".into();
        assert_eq!(wrong_mime.validate(&r), Err(MediaError::UnsupportedMime));

        let mut empty = ok.clone();
        empty.data.clear();
        assert_eq!(empty.validate(&r), Err(MediaError::Empty));

        let mut big = ok;
        big.data = vec![0; r.max_bytes as usize + 1];
        assert_eq!(big.validate(&r), Err(MediaError::TooLarge));
    }

    #[test]
    fn potongan_bolak_balik_utuh() {
        let data: Vec<u8> = (0..CHUNK_BYTES * 2 + 5).map(|i| i as u8).collect();
        let chunks = chunk_data("req-1", &data).unwrap();
        assert_eq!(chunks.len(), 3);
        assert!(!chunks[0].last && !chunks[1].last && chunks[2].last);

        let mut asm = MediaAssembler::new("req-1", data.len() as u64).unwrap();
        for c in &chunks {
            let wire = c.encode().unwrap();
            let back = MediaChunk::decode(&wire, CHUNK_BYTES).unwrap();
            assert_eq!(&back, c);
            asm.push(&back).unwrap();
        }
        assert_eq!(asm.finish(), Ok(data));
    }

    #[test]
    fn urutan_salah_dan_potongan_berlebih_ditolak() {
        let chunks = chunk_data("req-1", &vec![7u8; CHUNK_BYTES + 1]).unwrap();
        let mut asm = MediaAssembler::new("req-1", 1024).unwrap();
        assert_eq!(asm.push(&chunks[0]), Err(MediaError::TooLarge));
        let mut asm = MediaAssembler::new("req-1", 1 << 20).unwrap();
        assert_eq!(asm.push(&chunks[1]), Err(MediaError::OutOfOrder));
        assert_eq!(asm.push(&chunks[0]), Ok(false));
        assert_eq!(asm.push(&chunks[0]), Err(MediaError::OutOfOrder));
    }

    #[test]
    fn belum_lengkap_ditolak() {
        let partial = MediaChunk {
            request_id: "req-1".into(),
            seq: 0,
            last: false,
            data: vec![1, 2, 3],
        };
        let mut asm = MediaAssembler::new("req-1", 10).unwrap();
        assert_eq!(asm.push(&partial), Ok(false));
        assert_eq!(asm.finish(), Err(MediaError::Incomplete));
    }

    #[test]
    fn wire_rusak_ditolak() {
        assert_eq!(MediaChunk::decode(b"", 10), Err(MediaError::InvalidChunk));
        let good = chunk_data("req-1", &[1, 2, 3]).unwrap()[0]
            .encode()
            .unwrap();
        let mut bad_magic = good.clone();
        bad_magic[0] = b'X';
        assert_eq!(
            MediaChunk::decode(&bad_magic, 10),
            Err(MediaError::InvalidChunk)
        );
        let mut bad_last = good.clone();
        bad_last[9] = 2;
        assert_eq!(
            MediaChunk::decode(&bad_last, 10),
            Err(MediaError::InvalidChunk)
        );
        assert_eq!(MediaChunk::decode(&good, 2), Err(MediaError::TooLarge));
    }
}
