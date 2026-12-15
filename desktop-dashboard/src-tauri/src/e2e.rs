//! Adapter E2E: jembatan tipis dari inti Rust (`opg-core` pairing/sesi +
//! `opg-net` transport) ke command Tauri. Semuanya ADDITIF — command lama di
//! `lib.rs` tetap seperti semula. Command baru diprefiks `e2e_` dan, seperti
//! command lain, otomatis terkunci di balik gate `lock::command_allowed` saat
//! dashboard belum dibuka.
//!
//! M2 T1 fokusnya membuktikan inti Rust bisa dipanggil dari crate desktop
//! (kompilasi + jalur happy-path), bukan protokol UI penuh. Pairing per-langkah
//! lewat IPC (yang butuh menyimpan state SPAKE2 antar-panggilan) menyusul di
//! tugas protokol UI; di sini pairing dijalankan sebagai self-test in-process.

use std::time::Duration;

use opg_core::{
    PairedPeer, PairingError, PairingRole, Session, establish_session_id, generate_keypair,
    generate_pairing_code, pair_begin, pair_exchange, pair_finish, session_nonce,
};
use opg_net::{mdns, tcp};
use serde::Serialize;

/// Hasil self-test pairing yang dikirim ke UI.
#[derive(Serialize)]
pub struct PairCheck {
    pub orang_tua_name: String,
    pub anak_name: String,
    pub cocok: bool,
}

/// Peer mDNS yang ditemukan di LAN.
#[derive(Serialize)]
pub struct MdnsPeer {
    pub addr: String,
    pub port: u16,
}

/// Jalankan tiga langkah pairing SPAKE2 (A=orang tua, B=anak) in-process dan
/// kembalikan kedua identitas hasil + public key asli tiap sisi, agar pemanggil
/// bisa memastikan tiap sisi benar-benar belajar public key lawannya.
pub(crate) fn pair_happy_path(
    code: &str,
) -> Result<(PairedPeer, PairedPeer, Vec<u8>, Vec<u8>), PairingError> {
    let kp_a = generate_keypair();
    let kp_b = generate_keypair();
    let pub_a = kp_a.public.clone();
    let pub_b = kp_b.public.clone();

    let (started_a, msg_a) = pair_begin(code, PairingRole::A);
    let (started_b, msg_b) = pair_begin(code, PairingRole::B);

    let (await_a, sealed_a) = pair_exchange(started_a, &kp_a, "Orang Tua", msg_b)?;
    let (await_b, sealed_b) = pair_exchange(started_b, &kp_b, "Anak", msg_a)?;

    // Tiap sisi menyelesaikan dengan identitas tersegel lawan.
    let peer_a = pair_finish(await_a, sealed_b)?; // A belajar identitas B (anak)
    let peer_b = pair_finish(await_b, sealed_a)?; // B belajar identitas A (orang tua)

    Ok((peer_a, peer_b, pub_a, pub_b))
}

/// Kode pairing 6 digit sekali-pakai.
#[tauri::command]
pub fn e2e_pairing_code() -> String {
    generate_pairing_code()
}

/// Self-test pairing E2E: mem-pairing dua sisi in-process memakai `code` dan
/// melaporkan apakah kedua sisi saling mengenali public key.
#[tauri::command]
pub fn e2e_pair_selftest(code: String) -> Result<PairCheck, String> {
    let (peer_a, peer_b, pub_a, pub_b) = pair_happy_path(&code).map_err(|e| e.to_string())?;
    Ok(PairCheck {
        // peer_b = identitas A (orang tua) seperti dilihat anak; peer_a = identitas B (anak).
        orang_tua_name: peer_b.name,
        anak_name: peer_a.name,
        cocok: peer_a.public == pub_b && peer_b.public == pub_a,
    })
}

/// Self-test sesi E2E: turunkan session-id dari dua nonce segar, bangun sesi di
/// kedua sisi, lalu segel di satu sisi dan buka di sisi lain. Mengembalikan
/// plaintext yang berhasil dibuka ("halo pagari") bila jalur utuh.
#[tauri::command]
pub fn e2e_session_selftest() -> Result<String, String> {
    let kp_a = generate_keypair();
    let kp_b = generate_keypair();
    let pub_a = kp_a.public.clone();
    let pub_b = kp_b.public.clone();

    let nonce_a = session_nonce();
    let nonce_b = session_nonce();
    let sid = establish_session_id(&nonce_a, &nonce_b);

    let mut sess_a = Session::new(kp_a, pub_b, sid);
    let mut sess_b = Session::new(kp_b, pub_a, sid);

    let sealed = sess_a
        .seal_message(1_000, b"halo pagari")
        .map_err(|e| e.to_string())?;
    let opened = sess_b.open_message(&sealed).map_err(|e| e.to_string())?;
    String::from_utf8(opened).map_err(|e| e.to_string())
}

/// Self-test transport TCP: kirim satu frame length-prefixed dari klien ke
/// server loopback dan baca kembali. Mengembalikan jumlah byte payload.
#[tauri::command]
pub fn e2e_tcp_selftest() -> Result<usize, String> {
    let listener = tcp::listen("127.0.0.1:0").map_err(|e| e.to_string())?;
    let addr = listener.local_addr().map_err(|e| e.to_string())?;
    let payload = b"ping-e2e".to_vec();

    let server = std::thread::spawn(move || -> std::io::Result<Vec<u8>> {
        let (mut stream, _) = listener.accept()?;
        tcp::read_frame(&mut stream)
    });

    let mut client = tcp::connect(addr).map_err(|e| e.to_string())?;
    tcp::write_frame(&mut client, &payload).map_err(|e| e.to_string())?;

    let got = server
        .join()
        .map_err(|_| "thread server panik".to_string())?
        .map_err(|e| e.to_string())?;
    if got != payload {
        return Err("frame tak cocok".to_string());
    }
    Ok(got.len())
}

/// Browse mDNS `_opg._tcp` di LAN sekali, tunggu sampai `timeout_ms`.
/// Mengembalikan peer pertama yang valid, atau `None` bila tak ada.
#[tauri::command]
pub fn e2e_mdns_browse_once(timeout_ms: u64) -> Result<Option<MdnsPeer>, String> {
    let browser = mdns::browse().map_err(|e| e.to_string())?;
    Ok(browser
        .next_peer(Duration::from_millis(timeout_ms))
        .map(|p| MdnsPeer {
            addr: p.addr.to_string(),
            port: p.port,
        }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pairing_happy_path_saling_kenal() {
        let (peer_a, peer_b, pub_a, pub_b) =
            pair_happy_path("123456").expect("pairing happy-path gagal");
        // A (orang tua) belajar identitas B (anak), dan sebaliknya.
        assert_eq!(peer_a.public, pub_b, "A harus belajar public B");
        assert_eq!(peer_b.public, pub_a, "B harus belajar public A");
        assert_eq!(peer_a.name, "Anak");
        assert_eq!(peer_b.name, "Orang Tua");
    }

    #[test]
    fn pairing_kode_salah_ditolak() {
        // Sisi dengan kode berbeda tak boleh menyelesaikan pairing.
        let kp_a = generate_keypair();
        let kp_b = generate_keypair();
        let (started_a, msg_a) = pair_begin("111111", PairingRole::A);
        let (started_b, msg_b) = pair_begin("999999", PairingRole::B);
        let ex_a = pair_exchange(started_a, &kp_a, "Orang Tua", msg_b);
        let ex_b = pair_exchange(started_b, &kp_b, "Anak", msg_a);
        // Pertukaran bisa jadi menghasilkan kunci kanal berbeda; finish harus gagal
        // di setidaknya satu sisi (kode tak cocok → CodeMismatch).
        let gagal = match (ex_a, ex_b) {
            (Ok((await_a, sealed_a)), Ok((await_b, sealed_b))) => {
                pair_finish(await_a, sealed_b).is_err() || pair_finish(await_b, sealed_a).is_err()
            }
            _ => true,
        };
        assert!(gagal, "pairing dengan kode berbeda harus gagal");
    }
}
