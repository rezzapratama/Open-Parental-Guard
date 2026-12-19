//! Gerbang "M1 hijau": dua endpoint di satu proses, lewat TCP 127.0.0.1 nyata,
//! melakukan pairing SPAKE2 lalu bertukar pesan sesi E2E dengan anti-replay.
//! Discovery mDNS tidak dipakai di sini (multicast tak andal di container) —
//! parent connect langsung ke alamat listener child.

use opg_core::{
    establish_session_id, generate_keypair, pair_begin, pair_exchange, pair_finish, session_nonce,
    PairingRole, Session,
};
use opg_net::tcp::{connect, read_frame, write_frame};
use std::net::TcpListener;
use std::thread;

#[test]
fn pairing_lalu_sesi_lewat_tcp_loopback() {
    let code = "428071";
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();

    // CHILD (role B): terima koneksi, pairing, lalu kirim 3 pesan sesi berurutan.
    let child = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let anak = generate_keypair();
        let (started, my_spake) = pair_begin(code, PairingRole::B);
        write_frame(&mut stream, &my_spake).unwrap();
        let peer_spake = read_frame(&mut stream).unwrap();
        let (awaiting, my_id) = pair_exchange(started, &anak, "anak", peer_spake).unwrap();
        write_frame(&mut stream, &my_id).unwrap();
        let peer_id = read_frame(&mut stream).unwrap();
        let ortu = pair_finish(awaiting, peer_id).unwrap();
        assert_eq!(ortu.name, "ortu");

        // Establish: tukar nonce segar koneksi ini → session_id (epoch).
        let my_nonce = session_nonce();
        write_frame(&mut stream, &my_nonce).unwrap();
        let peer_nonce: [u8; 16] = read_frame(&mut stream).unwrap().try_into().unwrap();
        let sid = establish_session_id(&my_nonce, &peer_nonce);

        let mut sess = Session::new(anak, ortu.public.clone(), sid);
        for i in 0..3u64 {
            let payload = format!("lokasi #{i}");
            let msg = sess.seal_message(1_000 + i, payload.as_bytes()).unwrap();
            write_frame(&mut stream, &msg).unwrap();
        }
    });

    // PARENT (role A): connect, pairing, terima 3 pesan, lalu uji replay.
    let mut stream = connect(addr).unwrap();
    let ortu = generate_keypair();
    let (started, my_spake) = pair_begin(code, PairingRole::A);
    write_frame(&mut stream, &my_spake).unwrap();
    let peer_spake = read_frame(&mut stream).unwrap();
    let (awaiting, my_id) = pair_exchange(started, &ortu, "ortu", peer_spake).unwrap();
    write_frame(&mut stream, &my_id).unwrap();
    let peer_id = read_frame(&mut stream).unwrap();
    let anak = pair_finish(awaiting, peer_id).unwrap();
    assert_eq!(anak.name, "anak");

    let my_nonce = session_nonce();
    write_frame(&mut stream, &my_nonce).unwrap();
    let peer_nonce: [u8; 16] = read_frame(&mut stream).unwrap().try_into().unwrap();
    let sid = establish_session_id(&my_nonce, &peer_nonce);

    let mut sess = Session::new(ortu, anak.public.clone(), sid);
    let first = read_frame(&mut stream).unwrap();
    assert_eq!(sess.open_message(&first).unwrap(), b"lokasi #0");
    let second = read_frame(&mut stream).unwrap();
    assert_eq!(sess.open_message(&second).unwrap(), b"lokasi #1");
    let third = read_frame(&mut stream).unwrap();
    assert_eq!(sess.open_message(&third).unwrap(), b"lokasi #2");

    // Replay pesan pertama → ditolak (ctr sudah lewat).
    assert!(sess.open_message(&first).is_err());

    child.join().unwrap();
}
