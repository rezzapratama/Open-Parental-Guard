//! Transport TCP LAN: kirim/terima satu frame length-prefixed (format `opg-core::wire`:
//! u32 BE panjang || payload). Blocking; cukup untuk kanal LAN terurut M1.

use opg_core::{encode_frame, MAX_FRAME};
use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream, ToSocketAddrs};
use std::time::Duration;

/// Batas baca default: peer yang menggantung (slowloris) tak boleh memaku thread.
pub const READ_TIMEOUT: Duration = Duration::from_secs(30);
/// Potongan baca; buffer tumbuh sesuai byte yang BENAR-BENAR tiba, bukan panjang
/// yang diklaim header — mencegah 4 byte jahat memaku memori sebesar MAX_FRAME.
const READ_CHUNK: usize = 64 * 1024;

pub fn listen(addr: impl ToSocketAddrs) -> io::Result<TcpListener> {
    TcpListener::bind(addr)
}

pub fn connect(addr: impl ToSocketAddrs) -> io::Result<TcpStream> {
    let stream = TcpStream::connect(addr)?;
    stream.set_read_timeout(Some(READ_TIMEOUT))?;
    Ok(stream)
}

/// Tulis satu frame (header panjang + payload) ke stream.
pub fn write_frame(stream: &mut impl Write, payload: &[u8]) -> io::Result<()> {
    let framed = encode_frame(payload)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "payload melebihi MAX_FRAME"))?;
    stream.write_all(&framed)
}

/// Baca tepat satu frame dari stream (blocking). Tolak header di atas MAX_FRAME
/// sebelum mengalokasikan, dan tumbuhkan buffer per potongan sesuai byte yang
/// tiba (bukan panjang klaim header) agar header jahat tak memaku memori.
///
/// Untuk peer tak-tepercaya (mis. stream hasil `accept`), pemanggil WAJIB
/// `set_read_timeout` pada stream — `connect` sudah memasang [`READ_TIMEOUT`];
/// listener menyerahkan pemasangan ke pemanggil accept.
pub fn read_frame(stream: &mut impl Read) -> io::Result<Vec<u8>> {
    let mut len_buf = [0u8; 4];
    stream.read_exact(&mut len_buf)?;
    let len = u32::from_be_bytes(len_buf) as usize;
    if len > MAX_FRAME {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "frame melebihi MAX_FRAME",
        ));
    }
    let mut payload = Vec::with_capacity(len.min(READ_CHUNK));
    let mut chunk = [0u8; READ_CHUNK];
    let mut remaining = len;
    while remaining > 0 {
        let want = remaining.min(READ_CHUNK);
        stream.read_exact(&mut chunk[..want])?;
        payload.extend_from_slice(&chunk[..want]);
        remaining -= want;
    }
    Ok(payload)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    #[test]
    fn frame_bolak_balik_loopback() {
        let listener = listen("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let got = read_frame(&mut s).unwrap();
            write_frame(&mut s, &got).unwrap(); // echo
        });
        let mut c = connect(addr).unwrap();
        write_frame(&mut c, b"halo dunia").unwrap();
        let echo = read_frame(&mut c).unwrap();
        assert_eq!(echo, b"halo dunia");
        server.join().unwrap();
    }

    #[test]
    fn header_raksasa_ditolak_tanpa_alokasi() {
        // Header mengklaim MAX_FRAME+1 → ditolak sebelum alokasi apa pun.
        let mut buf: &[u8] = &((MAX_FRAME as u32 + 1).to_be_bytes());
        let err = read_frame(&mut buf).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
    }
}
