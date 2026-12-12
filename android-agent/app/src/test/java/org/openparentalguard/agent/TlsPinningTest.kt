package org.openparentalguard.agent

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.openparentalguard.agent.pairing.TlsPinning

class TlsPinningTest {
    @Test fun hex_pads_every_byte_to_two_lowercase_digits() {
        assertEquals("000aff", TlsPinning.hex(byteArrayOf(0, 10, -1)))
    }

    @Test fun first_pairing_trusts_on_first_use() {
        assertTrue(TlsPinning.accept("deadbeef", null))
    }

    @Test fun a_pinned_phone_accepts_only_its_own_cert() {
        assertTrue(TlsPinning.accept("abc123", "abc123"))
        assertFalse(TlsPinning.accept("abc123", "someoneelse"))
    }

    @Test fun sync_is_refused_until_a_cert_is_pinned() {
        assertFalse(TlsPinning.pinnedSyncAllowed(null)) // paired before sec1 / not paired
        assertFalse(TlsPinning.pinnedSyncAllowed(""))
        assertTrue(TlsPinning.pinnedSyncAllowed("0c1dbef9"))
    }

    @Test(expected = IllegalStateException::class)
    fun pinning_refuses_a_plain_http_connection() {
        // openConnection() does not connect, so no network is needed.
        val conn = java.net.URL("http://127.0.0.1:1/").openConnection() as java.net.HttpURLConnection
        TlsPinning.applyPinned(conn, "0c1dbef9")
    }
}
