package org.openparentalguard.agent.pairing

import uniffi.opg_core.KeyPair
import uniffi.opg_core.generateKeypair
import uniffi.opg_core.generatePairingCode
import uniffi.opg_core.open as opgOpen
import uniffi.opg_core.seal as opgSeal

/**
 * Pembungkus tipis Kotlin di atas inti Rust `opg-core` (lewat binding UniFFI).
 *
 * Tujuannya satu: membuktikan inti kripto/pairing yang sama dipakai desktop
 * bisa dipanggil langsung dari kode Android, tanpa menduplikasi logika di
 * Kotlin. Semua primitif E2E (kunci, kode pairing, seal/open) berasal dari
 * `opg-core`; file ini hanya meneruskan panggilan.
 *
 * Catatan lingkup (M2 T2): hanya fungsi yang benar-benar diekspos `opg-core`
 * via `#[uniffi::export]` yang dibungkus di sini — `generate_keypair`,
 * `generate_pairing_code`, `seal`, `open`. Handshake pairing per-langkah
 * (`pair_begin`/`exchange`/`finish`) menyimpan state SPAKE2 antar-panggilan,
 * jadi butuh handle objek lintas-FFI; itu menyusul di tugas protokol pairing
 * UI, bukan di sini. File ini ADDITIF: kode TLS lama (PairingClient/TlsPinning)
 * tidak disentuh.
 */
object E2EPairing {

    /** Enam digit kode pairing, dibuat oleh RNG di inti Rust. */
    fun pairingCode(): String = generatePairingCode()

    /** Pasangan kunci X25519 baru dari inti Rust. Rahasia jangan pernah keluar perangkat. */
    fun newKeyPair(): KeyPair = generateKeypair()

    /**
     * Enkripsi `plaintext` dari `sender` ke `recipientPublic` dengan AAD terikat.
     * Membungkus `opg_core::seal`.
     */
    fun seal(sender: KeyPair, recipientPublic: ByteArray, aad: ByteArray, plaintext: ByteArray): ByteArray =
        opgSeal(sender, recipientPublic, aad, plaintext)

    /**
     * Dekripsi `sealed` yang dikirim `senderPublic` untuk `recipient` dengan AAD sama.
     * Membungkus `opg_core::open`.
     */
    fun open(recipient: KeyPair, senderPublic: ByteArray, aad: ByteArray, sealed: ByteArray): ByteArray =
        opgOpen(recipient, senderPublic, aad, sealed)
}
