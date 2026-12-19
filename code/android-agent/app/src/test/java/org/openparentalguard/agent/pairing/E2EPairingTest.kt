package org.openparentalguard.agent.pairing

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.BeforeClass
import org.junit.Test
import java.io.File

/**
 * Uji JVM (host) yang membuktikan inti Rust `opg-core` benar-benar terpanggil
 * dari Kotlin lewat binding UniFFI.
 *
 * JNA memuat native library host (`libopg_core.dylib`/`.so`) dari
 * `jna.library.path`. Di host test kita arahkan ke keluaran build cargo
 * desktop (`opg-core/target/debug`) — bukan .so Android ABI, yang hanya perlu
 * saat berjalan di perangkat. Build .so Android butuh NDK (lihat Matriks
 * Kesetaraan Fitur); uji ini sengaja memakai lib host agar hijau tanpa NDK.
 */
class E2EPairingTest {

    companion object {
        @BeforeClass
        @JvmStatic
        fun pointJnaAtHostLib() {
            // Working dir unit test = modul app. Naik ke root repo, lalu target cargo.
            val dir = File("../../opg-core/target/debug").canonicalFile
            val built = dir.listFiles { f -> f.name.matches(Regex("libopg_core\\.(dylib|so)")) }
            // CI Linux tak membangun lib host → lewati uji, bukan gagal. Lokal (lib ada) tetap jalan.
            org.junit.Assume.assumeTrue(
                "Native opg-core host belum dibuild — uji dilewati. Jalankan: (cd opg-core && cargo build --lib). " +
                    "Dicari di $dir",
                built != null && built.isNotEmpty(),
            )
            val prev = System.getProperty("jna.library.path")
            System.setProperty(
                "jna.library.path",
                if (prev.isNullOrEmpty()) dir.path else "$prev${File.pathSeparator}${dir.path}",
            )
        }
    }

    @Test
    fun pairingCode_isSixDigits() {
        val code = E2EPairing.pairingCode()
        assertTrue("kode pairing harus 6 digit, dapat '$code'", code.matches(Regex("\\d{6}")))
    }

    @Test
    fun sealOpen_roundTrips() {
        // Round-trip E2E lintas-FFI: bukti seal/open inti Rust jalan dari Kotlin.
        val alice = E2EPairing.newKeyPair()
        val bob = E2EPairing.newKeyPair()
        val aad = "sesi-uji".toByteArray()
        val msg = "halo pagari".toByteArray()

        val sealed = E2EPairing.seal(alice, bob.public, aad, msg)
        val opened = E2EPairing.open(bob, alice.public, aad, sealed)

        assertArrayEquals(msg, opened)
        assertEquals(32, alice.public.size)
    }
}
