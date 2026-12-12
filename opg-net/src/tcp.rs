//! Transport TCP LAN: kirim/terima satu frame length-prefixed (format `opg-core::wire`:
//! u32 BE panjang || payload). Blocking; cukup untuk kanal LAN terurut M1.

use opg_core::{encode_frame, MAX_FRAME};
use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream, ToSocketAddrs};

pub fn listen(addr: impl ToSocketAddrs) -> io::Result<TcpListener> {
    TcpListener::bind(addr)
}

pub fn connect(addr: impl ToSocketAddrs) -> io::Result<TcpStream> {
    TcpStream::connect(addr)
}

/// Tulis satu frame (header panjang + payload) ke stream.
pub fn write_frame(stream: &mut impl Write, payload: &[u8]) -> io::Result<()> {
    let framed = encode_frame(payload)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "payload melebihi MAX_FRAME"))?;
    stream.write_all(&framed)
}

/// Baca tepat satu frame dari stream (blocking). Tolak header di atas MAX_FRAME
/// sebelum mengalokasikan — lindungi dari header jahat.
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
    let mut payload = vec![0u8; len];
    stream.read_exact(&mut payload)?;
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
}
