//! Parsing pertanyaan DNS dan penyusunan jawaban NXDOMAIN.
//!
//! Hanya header dan bagian pertanyaan yang dibaca; isi jawaban tidak pernah
//! diinspeksi atau disimpan.

use std::fmt;

/// Satu pertanyaan DNS dari paket kueri.
#[derive(uniffi::Record, serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct DnsQuestion {
    pub id: u16,
    pub name: String,
    pub qtype: u16,
}

const HEADER_LEN: usize = 12;

/// Parse pertanyaan pertama. `None` bila paket rusak atau tanpa pertanyaan.
pub fn parse_question(packet: &[u8]) -> Option<DnsQuestion> {
    if packet.len() < HEADER_LEN {
        return None;
    }
    let id = u16::from_be_bytes([packet[0], packet[1]]);
    let qdcount = u16::from_be_bytes([packet[4], packet[5]]);
    if qdcount == 0 {
        return None;
    }
    let (name, offset) = read_name(packet, HEADER_LEN)?;
    if offset + 4 > packet.len() {
        return None;
    }
    let qtype = u16::from_be_bytes([packet[offset], packet[offset + 1]]);
    Some(DnsQuestion { id, name, qtype })
}

/// Jawaban NXDOMAIN untuk kueri yang diblokir: ID dan bagian pertanyaan
/// dipertahankan, tanpa jawaban. `None` bila paket tidak dapat diparse.
pub fn nxdomain(packet: &[u8]) -> Option<Vec<u8>> {
    parse_question(packet)?;
    let (_, offset) = read_name(packet, HEADER_LEN)?;
    let question = packet.get(HEADER_LEN..offset + 4)?;
    let mut out = Vec::with_capacity(HEADER_LEN + question.len());
    out.extend_from_slice(&packet[0..2]); // ID
    out.extend_from_slice(&[0x81, 0x83]); // QR=1, RD=1, RA=1, RCODE=3 (NXDOMAIN)
    out.extend_from_slice(&[0x00, 0x01]); // QDCOUNT
    out.extend_from_slice(&[0x00, 0x00, 0x00, 0x00, 0x00, 0x00]); // AN, NS, AR
    out.extend_from_slice(question);
    Some(out)
}

/// Baca nama berlabel, mengikuti paling banyak satu pointer kompresi.
/// Mengembalikan nama huruf kecil dan offset setelah nama di paket asli.
fn read_name(packet: &[u8], start: usize) -> Option<(String, usize)> {
    let mut labels: Vec<String> = Vec::new();
    let mut offset = start;
    let mut end = start;
    let mut jumped = false;
    let mut hops = 0usize;
    loop {
        let len = *packet.get(offset)?;
        if len & 0xC0 == 0xC0 {
            let low = *packet.get(offset + 1)? as usize;
            let target = (((len & 0x3F) as usize) << 8) | low;
            if !jumped {
                end = offset + 2;
            }
            jumped = true;
            hops += 1;
            if hops > 1 || target >= packet.len() {
                return None;
            }
            offset = target;
            continue;
        }
        if len == 0 {
            if !jumped {
                end = offset + 1;
            }
            break;
        }
        let len = len as usize;
        let label = packet.get(offset + 1..offset + 1 + len)?;
        labels.push(String::from_utf8_lossy(label).to_ascii_lowercase());
        offset += 1 + len;
    }
    Some((labels.join("."), end))
}

impl fmt::Display for DnsQuestion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (type {})", self.name, self.qtype)
    }
}

/// Versi UniFFI: parse pertanyaan dari paket DNS.
#[uniffi::export]
pub fn dns_question(packet: Vec<u8>) -> Option<DnsQuestion> {
    parse_question(&packet)
}

/// Versi UniFFI: susun NXDOMAIN dari paket DNS.
#[uniffi::export]
pub fn dns_nxdomain(packet: Vec<u8>) -> Option<Vec<u8>> {
    nxdomain(&packet)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn query(name: &str, qtype: u16) -> Vec<u8> {
        let mut packet = vec![0x12, 0x34, 0x01, 0x00, 0x00, 0x01, 0, 0, 0, 0, 0, 0];
        for label in name.split('.') {
            packet.push(label.len() as u8);
            packet.extend_from_slice(label.as_bytes());
        }
        packet.push(0);
        packet.extend_from_slice(&qtype.to_be_bytes());
        packet.extend_from_slice(&1u16.to_be_bytes());
        packet
    }

    #[test]
    fn parses_a_plain_question() {
        let q = parse_question(&query("Example.COM", 1)).unwrap();
        assert_eq!(q.id, 0x1234);
        assert_eq!(q.name, "example.com");
        assert_eq!(q.qtype, 1);
    }

    #[test]
    fn parses_a_compressed_question_name() {
        // Header + pointer to offset 18, then qtype/qclass, then the name at 18.
        let mut packet = vec![0xAB, 0xCD, 0x01, 0x00, 0x00, 0x01, 0, 0, 0, 0, 0, 0];
        packet.extend_from_slice(&[0xC0, 18, 0x00, 0x01, 0x00, 0x01]);
        packet.extend_from_slice(&[6]);
        packet.extend_from_slice(b"contoh");
        packet.extend_from_slice(&[3]);
        packet.extend_from_slice(b"com");
        packet.push(0);
        let q = parse_question(&packet).unwrap();
        assert_eq!(q.name, "contoh.com");
    }

    #[test]
    fn rejects_short_or_empty_packets() {
        assert_eq!(parse_question(&[]), None);
        assert_eq!(parse_question(&[0; 11]), None);
        let mut no_question = query("a.com", 1);
        no_question[4..6].copy_from_slice(&0u16.to_be_bytes());
        assert_eq!(parse_question(&no_question), None);
        // A pointer loop must not hang.
        let mut looped = vec![0x01, 0x02, 0x01, 0x00, 0x00, 0x01, 0, 0, 0, 0, 0, 0];
        looped.extend_from_slice(&[0xC0, 12]);
        assert_eq!(parse_question(&looped), None);
    }

    #[test]
    fn nxdomain_keeps_the_id_and_question() {
        let q = query("example.com", 28);
        let reply = nxdomain(&q).unwrap();
        assert_eq!(&reply[0..2], &q[0..2]);
        assert_eq!(reply[2] & 0x80, 0x80); // QR
        assert_eq!(reply[3] & 0x0F, 3); // NXDOMAIN
        assert_eq!(&reply[6..8], &[0, 0]); // ANCOUNT
        assert_eq!(&reply[12..], &q[12..]); // question section verbatim
        assert_eq!(nxdomain(&[]), None);
    }
}
