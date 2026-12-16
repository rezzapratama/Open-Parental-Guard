//! Pengiriman media lewat frame TCP yang sudah ada.
//!
//! Satu potongan media (`opg-core::media::MediaChunk`) menjadi satu frame.
//! Penerima merakit ulang dengan batas ukuran dari permintaan.

use opg_core::media::{
    chunk_data, MediaAssembler, MediaCapture, MediaCaptureHeader, MediaChunk, MediaError,
    MediaRequest, CHUNK_BYTES,
};
use std::io::{self, Read, Write};

fn media_err(e: MediaError) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, e.to_string())
}

/// Kirim semua potongan berurutan.
pub fn send_chunks(stream: &mut impl Write, chunks: &[MediaChunk]) -> io::Result<()> {
    for chunk in chunks {
        let wire = chunk.encode().map_err(media_err)?;
        crate::tcp::write_frame(stream, &wire)?;
    }
    Ok(())
}

/// Terima potongan sampai yang bertanda `last`, lalu kembalikan data utuh.
/// Batas `max_bytes` dipakai sejak potongan pertama.
pub fn recv_media(stream: &mut impl Read, request_id: &str, max_bytes: u64) -> io::Result<Vec<u8>> {
    let mut asm = MediaAssembler::new(request_id, max_bytes).map_err(media_err)?;
    loop {
        let frame = crate::tcp::read_frame(stream)?;
        let chunk = MediaChunk::decode(&frame, CHUNK_BYTES).map_err(media_err)?;
        if asm.push(&chunk).map_err(media_err)? {
            return asm.finish().map_err(media_err);
        }
    }
}

/// Kirim satu capture: header dulu, lalu potongan data.
pub fn send_capture(stream: &mut impl Write, capture: &MediaCapture) -> io::Result<()> {
    let header = MediaCaptureHeader::of(capture);
    let wire = header.encode().map_err(media_err)?;
    crate::tcp::write_frame(stream, &wire)?;
    let chunks = chunk_data(&capture.request_id, &capture.data).map_err(media_err)?;
    send_chunks(stream, &chunks)
}

/// Terima satu capture untuk `request`, lalu cocokkan metadata dan ukurannya.
/// Batas ukuran dari permintaan berlaku sejak potongan pertama.
pub fn recv_capture(stream: &mut impl Read, request: &MediaRequest) -> io::Result<MediaCapture> {
    let frame = crate::tcp::read_frame(stream)?;
    let header = MediaCaptureHeader::decode(&frame).map_err(media_err)?;
    if header.request_id != request.id || header.kind != request.kind {
        return Err(media_err(MediaError::InvalidId));
    }
    let data = recv_media(stream, &request.id, request.max_bytes)?;
    if data.len() as u64 != header.total_bytes {
        return Err(media_err(MediaError::Incomplete));
    }
    let capture = MediaCapture {
        request_id: header.request_id,
        kind: header.kind,
        mime: header.mime,
        captured_at_ms: header.captured_at_ms,
        data,
    };
    capture.validate(request).map_err(media_err)?;
    Ok(capture)
}

#[cfg(test)]
mod tests {
    use super::*;
    use opg_core::media::{chunk_data, MediaKind, MediaLimits};
    use std::net::TcpListener;

    fn request() -> MediaRequest {
        MediaRequest {
            id: "req-9".into(),
            kind: MediaKind::Camera,
            max_bytes: MediaLimits::for_kind(MediaKind::Camera).max_bytes,
            max_duration_ms: 0,
            snapshot_only: true,
        }
    }

    fn capture(request_id: &str, data: Vec<u8>) -> MediaCapture {
        MediaCapture {
            request_id: request_id.into(),
            kind: MediaKind::Camera,
            mime: "image/jpeg".into(),
            captured_at_ms: 42,
            data,
        }
    }

    #[test]
    fn media_utuh_lewat_tcp() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let data: Vec<u8> = (0..CHUNK_BYTES + 123).map(|i| i as u8).collect();
        let sent = data.clone();
        let sender = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let chunks = chunk_data("req-1", &sent).unwrap();
            send_chunks(&mut stream, &chunks).unwrap();
        });
        let mut stream = crate::tcp::connect(addr).unwrap();
        let got = recv_media(&mut stream, "req-1", data.len() as u64).unwrap();
        assert_eq!(got, data);
        sender.join().unwrap();
    }

    #[test]
    fn batas_kecil_menolak_lebih_awal() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let sender = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let chunks = chunk_data("req-1", &vec![9u8; CHUNK_BYTES + 1]).unwrap();
            // Pengirim mungkin kena reset setelah penerima menolak.
            let _ = send_chunks(&mut stream, &chunks);
        });
        let mut stream = crate::tcp::connect(addr).unwrap();
        let err = recv_media(&mut stream, "req-1", 10).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
        sender.join().unwrap();
    }

    #[test]
    fn capture_utuh_lewat_tcp() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let data: Vec<u8> = (0..CHUNK_BYTES + 7).map(|i| i as u8).collect();
        let sent = capture("req-9", data);
        let sender = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            send_capture(&mut stream, &sent).unwrap();
        });
        let mut stream = crate::tcp::connect(addr).unwrap();
        let got = recv_capture(&mut stream, &request()).unwrap();
        assert_eq!(got.captured_at_ms, 42);
        assert_eq!(got.mime, "image/jpeg");
        assert_eq!(got.data.len(), CHUNK_BYTES + 7);
        sender.join().unwrap();
    }

    #[test]
    fn capture_menolak_id_permintaan_lain() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let sender = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            // Pengirim mungkin kena reset setelah penerima menolak header.
            let _ = send_capture(&mut stream, &capture("lain", vec![1u8; 8]));
        });
        let mut stream = crate::tcp::connect(addr).unwrap();
        let err = recv_capture(&mut stream, &request()).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
        sender.join().unwrap();
    }

    #[test]
    fn capture_menolak_ukuran_header_yang_tidak_cocok() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let data = vec![7u8; 100];
        let sender = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut header = MediaCaptureHeader::of(&capture("req-9", data.clone()));
            header.total_bytes += 1; // klaim lebih banyak dari yang dikirim
            crate::tcp::write_frame(&mut stream, &header.encode().unwrap()).unwrap();
            let chunks = chunk_data("req-9", &data).unwrap();
            let _ = send_chunks(&mut stream, &chunks);
        });
        let mut stream = crate::tcp::connect(addr).unwrap();
        let err = recv_capture(&mut stream, &request()).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
        sender.join().unwrap();
    }
}
