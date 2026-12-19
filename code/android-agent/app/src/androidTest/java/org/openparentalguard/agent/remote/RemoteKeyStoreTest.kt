package org.openparentalguard.agent.remote

import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.openparentalguard.agent.sync.RemoteKeyStore

@RunWith(AndroidJUnit4::class)
class RemoteKeyStoreTest {
    private val context = InstrumentationRegistry.getInstrumentation().targetContext

    @Test
    fun wrapsAndUnwrapsWithoutPlaintextOnDisk() {
        RemoteKeyStore.clear(context)
        val secret = "tskey-auth-test-1234567890"
        assertTrue(RemoteKeyStore.save(context, secret))
        assertTrue(RemoteKeyStore.hasKey(context))
        assertEquals(secret, RemoteKeyStore.load(context))
        val raw = java.io.File(context.noBackupFilesDir, "remote-authkey").readBytes()
        assertFalse(String(raw, Charsets.ISO_8859_1).contains(secret))
        RemoteKeyStore.clear(context)
        assertFalse(RemoteKeyStore.hasKey(context))
        assertNull(RemoteKeyStore.load(context))
    }

    @Test
    fun discardKeepsNothingReadable() {
        RemoteKeyStore.clear(context)
        assertTrue(RemoteKeyStore.save(context, "tskey-auth-discard"))
        RemoteKeyStore.discardKey(context)
        assertFalse(RemoteKeyStore.hasKey(context))
        assertNull(RemoteKeyStore.load(context))
        RemoteKeyStore.clear(context)
    }
}
