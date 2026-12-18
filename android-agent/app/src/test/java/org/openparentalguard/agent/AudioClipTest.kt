package org.openparentalguard.agent

import org.junit.Assert.assertEquals
import org.junit.Test
import org.openparentalguard.agent.remote.AudioClip

class AudioClipTest {
    @Test
    fun wavHeaderDescribesMono16Bit() {
        val wav = AudioClip.wav(ByteArray(320), 16_000)
        assertEquals("RIFF", String(wav, 0, 4, Charsets.US_ASCII))
        assertEquals("WAVE", String(wav, 8, 4, Charsets.US_ASCII))
        assertEquals("fmt ", String(wav, 12, 4, Charsets.US_ASCII))
        assertEquals("data", String(wav, 36, 4, Charsets.US_ASCII))
        assertEquals(44 + 320, wav.size)
    }
}
