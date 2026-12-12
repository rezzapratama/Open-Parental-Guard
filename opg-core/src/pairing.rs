//! Pairing: kode 6 digit acak-kriptografis untuk menautkan perangkat anak↔ortu.
//! Kode ditampilkan di satu perangkat dan dimasukkan di perangkat lain (atau QR).

use rand::{rngs::OsRng, RngCore};

/// Kode pairing 6 digit, nol di depan dipertahankan (mis. "007421").
#[uniffi::export]
pub fn generate_pairing_code() -> String {
    // 0..=999_999 seragam, tolak bias modulo.
    let n = loop {
        let v = OsRng.next_u32();
        // 4_294_000_000 adalah kelipatan 1_000_000 terbesar di bawah 2^32.
        if v < 4_294_000_000 {
            break v % 1_000_000;
        }
    };
    format!("{n:06}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selalu_enam_digit() {
        let mut saw_leading_zero = false;
        for _ in 0..2_000 {
            let kode = generate_pairing_code();
            assert_eq!(kode.len(), 6, "kode = {kode}");
            assert!(kode.chars().all(|c| c.is_ascii_digit()), "kode = {kode}");
            // kontrak {n:06}: nilai tetap <= 999_999, nol-depan dipertahankan.
            let v: u32 = kode.parse().expect("kode numerik");
            assert!(v <= 999_999, "kode = {kode}");
            if kode.starts_with('0') {
                saw_leading_zero = true;
            }
        }
        // ~90% peluang per iterasi → praktis pasti; menjaga {n:06} tak diganti to_string().
        assert!(
            saw_leading_zero,
            "kode nol-depan tak pernah muncul dalam 2000 iterasi"
        );
    }
}
