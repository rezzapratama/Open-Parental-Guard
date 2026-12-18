package org.openparentalguard.agent

import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.openparentalguard.agent.remote.CameraSnapshot

/** The real camera path: one JPEG still, never a stream. */
@RunWith(AndroidJUnit4::class)
class CameraSnapshotTest {
    @Test
    fun capturesOneJpeg() {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val jpeg = CameraSnapshot.capture(context, front = false)
            ?: CameraSnapshot.capture(context, front = true)
        assertNotNull("kamera harus menghasilkan satu potret", jpeg)
        assertTrue(jpeg!!.size > 0)
        assertEquals(0xFF.toByte(), jpeg[0])
        assertEquals(0xD8.toByte(), jpeg[1])
    }
}
