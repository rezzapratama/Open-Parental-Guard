package org.openparentalguard.agent.ui

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class BlockActivityTest {
    @Test
    fun everyReasonHasAnIndonesianExplanation() {
        val reasons = listOf("time_limit_exceeded", "downtime", "blocked_package", "lainnya")
        for (reason in reasons) {
            val message = BlockActivity.messageFor(reason)
            assertTrue("alasan $reason harus punya pesan", message.isNotBlank())
            assertTrue("pesan $reason harus bahasa Indonesia", message.contains("ini") || message.contains("orang tua") || message.contains("Waktu"))
        }
        assertNotEquals(BlockActivity.messageFor("downtime"), BlockActivity.messageFor("time_limit_exceeded"))
    }

    @Test
    fun unknownReasonFallsBackToTheGenericExplanation() {
        assertEquals(BlockActivity.messageFor("tidak-dikenal"), BlockActivity.messageFor(""))
    }
}
