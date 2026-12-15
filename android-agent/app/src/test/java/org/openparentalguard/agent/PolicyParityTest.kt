package org.openparentalguard.agent

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test
import uniffi.opg_core.AppAction
import uniffi.opg_core.DecisionReason
import uniffi.opg_core.PolicyException
import uniffi.opg_core.Weekday

/** Behaviour that used to live in CallPolicy, DomainMatcher, KeywordMatcher and Enforcement. */
class PolicyParityTest {

    @Test
    fun callRulesMatchTheOldKotlinPolicy() {
        val e = NativePolicy.engine(
            """{"call_rules":{"blocked":["0812-3456-7890"],"allowed":["+1 650 555 1234"],"allowed_only":true}}""",
        )
        assertTrue(e.shouldRejectCall("+6281234567890").reject)
        assertFalse(e.shouldRejectCall("+16505551234").reject)
        assertTrue(e.shouldRejectCall("6505559999").reject)
        assertTrue(e.shouldRejectCall(null).reject)
        assertFalse(NativePolicy.engine("""{"keywords":[]}""").shouldRejectCall(null).reject)
    }

    @Test
    fun keywordsMatchTheOldKotlinMatcher() {
        val e = NativePolicy.engine("""{"keywords":["judi online","cafe","kill"]}""")
        assertEquals(listOf("judi online", "cafe"), e.findKeywords("Main JUDI\n Online di Café!"))
        assertEquals(listOf("kill"), e.findKeywords("skills to kill"))
        assertTrue(e.findKeywords("skills only").isEmpty())
    }

    @Test
    fun appDecisionsFollowThePrecedence() {
        val e = NativePolicy.engine(
            """{"blocked_packages":["com.game"],"time_limits":{"com.chat":30},"downtime":[{"active":true,"days":["mon"],"start_minute":1320,"end_minute":1380}]}""",
        )
        assertEquals(AppAction.CLOSE, e.decideApp("com.game", 0uL, 60u, Weekday.MON, 0uL).action)
        assertEquals(
            DecisionReason.BLOCKED_PACKAGE,
            e.decideApp("com.game", 0uL, 60u, Weekday.MON, 0uL).reason,
        )
        assertEquals(AppAction.CLOSE, e.decideApp("com.chat", 1_800_000uL, 60u, Weekday.MON, 0uL).action)
        assertEquals(
            DecisionReason.TIME_LIMIT_EXCEEDED,
            e.decideApp("com.chat", 1_800_000uL, 60u, Weekday.MON, 0uL).reason,
        )
        assertEquals(AppAction.ALLOW, e.decideApp("com.chat", 1_799_999uL, 60u, Weekday.MON, 0uL).action)
        assertEquals(
            DecisionReason.DOWNTIME,
            e.decideApp("com.other", 0uL, 1330u, Weekday.MON, 0uL).reason,
        )
        assertEquals(
            AppAction.ALLOW,
            e.decideApp("com.other", 0uL, 60u, Weekday.MON, 5_000_000uL).action,
        )
    }

    @Test
    fun invalidPayloadKeepsTheLastGoodRules() {
        val e = NativePolicy.engine("""{"keywords":["judi"]}""")
        try {
            e.replaceRulesJson("""{"time_limits":{"a":-1}}""")
            fail("payload rusak harus ditolak")
        } catch (expected: PolicyException) {
            assertEquals(listOf("judi"), e.findKeywords("judi"))
        }
    }
}
