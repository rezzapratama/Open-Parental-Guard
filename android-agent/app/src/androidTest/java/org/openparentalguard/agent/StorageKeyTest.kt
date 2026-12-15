package org.openparentalguard.agent

import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.openparentalguard.agent.sync.StorageKey

/** The real Keystore path: wrap, unwrap, and start over after a wipe. */
@RunWith(AndroidJUnit4::class)
class StorageKeyTest {
    @Test
    fun the_wrapped_key_survives_and_clear_starts_over() {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        StorageKey.clear(context)
        val first = StorageKey.loadOrCreate(context)
        assertEquals(32, first.size)
        assertArrayEquals(first, StorageKey.loadOrCreate(context))
        StorageKey.clear(context)
        assertFalse(StorageKey.databasePath(context).exists())
        val second = StorageKey.loadOrCreate(context)
        assertEquals(32, second.size)
        assertNotEquals(first.toList(), second.toList())
        StorageKey.clear(context)
    }
}
