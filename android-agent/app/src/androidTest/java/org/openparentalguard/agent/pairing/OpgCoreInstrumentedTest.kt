package org.openparentalguard.agent.pairing

import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/**
 * Uji instrumented (berjalan di perangkat/emulator) yang membuktikan
 * `libopg_core.so` per-ABI benar-benar ter-`dlopen` dan FFI opg-core jalan di
 * runtime Android — bukan hanya di host JVM seperti [E2EPairingTest].
 *
 * Tak ada trik `jna.library.path`: JNA memuat `.so` yang terbundel di APK
 * (`lib/<abi>/libopg_core.so`). Panggilan FFI pertama memaksa pemuatan native.
 */
@RunWith(AndroidJUnit4::class)
class OpgCoreInstrumentedTest {

    @Test
    fun pairingCode_isSixDigits_onDevice() {
        val code = E2EPairing.pairingCode()
        assertTrue("kode pairing harus 6 digit, dapat '$code'", code.matches(Regex("\\d{6}")))
    }

    @Test
    fun sealOpen_roundTrips_onDevice() {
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
