package org.openparentalguard.agent

import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.openparentalguard.agent.remote.AudioClip
import org.openparentalguard.agent.service.AppMonitorAccessibilityService

/** Real microphone and screen paths, one short capture each. */
@RunWith(AndroidJUnit4::class)
class RemoteCaptureTest {
    @Test
    fun capturesShortWav() {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val wav = AudioClip.capture(context)
        assertNotNull("mikrofon harus menghasilkan klip", wav)
        assertEquals("RIFF", String(wav!!, 0, 4, Charsets.US_ASCII))
        assertEquals("WAVE", String(wav, 8, 4, Charsets.US_ASCII))
        assertTrue(wav.size > 44)
    }

    @Test
    fun capturesScreenJpeg() {
        val service = AppMonitorAccessibilityService.instance
        // Instrumentation can run outside the bound accessibility process.
        org.junit.Assume.assumeNotNull(service)
        val jpeg = service!!.captureScreenJpeg()
        assertNotNull("layanan aksesibilitas harus aktif", jpeg)
        assertEquals(0xFF.toByte(), jpeg!![0])
        assertEquals(0xD8.toByte(), jpeg[1])
    }
}
