//! Pengiriman media lewat frame TCP yang sudah ada.
//!
//! Satu potongan media (`opg-core::media::MediaChunk`) menjadi satu frame.
//! Penerima merakit ulang dengan batas ukuran dari permintaan.

use opg_core::media::{MediaAssembler, MediaChunk, MediaError, CHUNK_BYTES};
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

#[cfg(test)]
mod tests {
    use super::*;
    use opg_core::media::chunk_data;
    use std::net::TcpListener;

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
}
