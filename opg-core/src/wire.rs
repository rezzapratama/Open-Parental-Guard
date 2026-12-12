//! Framing wire length-prefixed untuk stream (TCP): `u32` big-endian panjang ||
//! payload. Murni & tanpa I/O — transport (opg-net) yang membaca/menulis byte.

/// Batas 1 frame (payload). Melindungi dari header panjang mustahil/penyerang.
pub const MAX_FRAME: usize = 16 * 1024 * 1024;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum WireError {
    #[error("frame melebihi batas {MAX_FRAME} byte")]
    TooLarge,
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
}
