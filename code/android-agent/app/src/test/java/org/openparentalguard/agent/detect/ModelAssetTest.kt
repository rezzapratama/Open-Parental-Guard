package org.openparentalguard.agent.detect

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ModelAssetTest {
    // Known SHA-256 values for "abc" and the empty string.
    private val abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    private val empty = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"

    @Test
    fun hashMatchesKnownValues() {
        assertEquals(abc, ModelAsset.sha256Hex("abc".toByteArray()))
        assertEquals(empty, ModelAsset.sha256Hex(ByteArray(0)))
    }

    @Test
    fun matchesOnlyTheExactLowercaseHash() {
        val bytes = "abc".toByteArray()
        assertTrue(ModelAsset.matches(bytes, abc))
        assertFalse(ModelAsset.matches(bytes, abc.uppercase()))
        assertFalse(ModelAsset.matches(bytes, abc.dropLast(1)))
        assertFalse(ModelAsset.matches(bytes, empty))
        assertFalse(ModelAsset.matches(bytes, "z".repeat(64)))
    }
}
