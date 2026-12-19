package org.openparentalguard.agent

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.openparentalguard.agent.sync.AlertThrottle
import org.openparentalguard.agent.sync.KeywordAlert
import org.openparentalguard.agent.sync.KeywordAlert.Companion.KIND_SEEN
import org.openparentalguard.agent.sync.KeywordAlert.Companion.KIND_SMS_RECEIVED
import org.openparentalguard.agent.sync.KeywordAlert.Companion.KIND_TYPED

/** What counts as a keyword hit, and when a repeat hit is held back. */
private fun find(text: String, keywords: List<String>): List<String> =
    NativePolicy.engine(
        org.json.JSONObject(mapOf("keywords" to org.json.JSONArray(keywords))).toString(),
    ).findKeywords(text)

class KeywordTest {

    @Test
    fun matchesIgnoringCaseAccentsAndSpacing() {
        val keywords = listOf("judi online", "cafe")
        assertEquals(keywords, find("Main JUDI\n   Online di Café!", keywords))
        assertEquals(listOf("café"), find("ke cafe", listOf("café"))) // accent only in the keyword
    }

    @Test
    fun returnsKeywordsAsTheParentWroteThem() {
        assertEquals(listOf("Narkoba"), find("jual narkoba", listOf("Narkoba")))
    }

    @Test
    fun onlyWholeWordsMatch() {
        assertTrue(find("first class skills; judicial", listOf("ass", "kill", "judi")).isEmpty())
        assertEquals(listOf("kill"), find("don't kill it", listOf("kill")))
        assertEquals(listOf("kill"), find("kill", listOf("kill"))) // whole text
        assertEquals(listOf("18+"), find("film 18+ gratis", listOf("18+")))
    }

    @Test
    fun aLaterOccurrenceCountsWhenTheFirstIsInsideAWord() {
        assertEquals(listOf("kill"), find("skills to kill", listOf("kill")))
    }

    @Test
    fun scriptsWithoutSpacesMatchInsideASentence() {
        assertEquals(listOf("赌博"), find("我想去赌博了", listOf("赌博")))
    }

    @Test
    fun blankKeywordsNeverMatch() {
        assertTrue(find("anything at all", listOf("", "   ")).isEmpty())
    }

    private fun alert(kind: String, timeMs: Long, app: String = "com.x") = KeywordAlert("judi", kind, app, "", timeMs)

    @Test
    fun throttleHoldsBackRepeatsInTheSameAppUntilTheCooldownEnds() {
        val t = AlertThrottle(cooldownMs = 100)
        assertTrue(t.admit(alert(KIND_SEEN, 0)))
        assertFalse(t.admit(alert(KIND_SEEN, 99)))
        assertTrue(t.admit(alert(KIND_SEEN, 50, app = "com.y"))) // another app counts on its own
        assertTrue(t.admit(alert(KIND_SEEN, 100)))
    }

    @Test
    fun typingHoldsBackItsOnScreenEchoButNotTheOtherWayRound() {
        val t = AlertThrottle(cooldownMs = 100)
        assertTrue(t.admit(alert(KIND_SEEN, 0)))
        assertTrue(t.admit(alert(KIND_TYPED, 10))) // seen first doesn't hide typing it
        assertFalse(t.admit(alert(KIND_SEEN, 105))) // the sent message showing up
    }

    @Test
    fun everySmsIsItsOwnAlert() {
        val t = AlertThrottle(cooldownMs = 100)
        val sms = KeywordAlert("judi", KIND_SMS_RECEIVED, "", "+6281", 0)
        assertTrue(t.admit(sms))
        assertTrue(t.admit(sms.copy(timeMs = 1)))
    }
}
