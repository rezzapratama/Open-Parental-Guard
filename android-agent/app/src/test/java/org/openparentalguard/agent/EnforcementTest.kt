package org.openparentalguard.agent

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.openparentalguard.agent.sync.Enforcement

class EnforcementTest {
    private val limits = mapOf("com.game" to 30)
    private val neverAsked: (String) -> Long = { error("usage queried for $it") }

    @Test
    fun a_blocked_app_goes_home() {
        assertTrue(Enforcement.shouldSendHome("com.video", setOf("com.video"), limits, neverAsked))
    }

    @Test
    fun an_app_goes_home_once_its_budget_is_used_up() {
        assertTrue(Enforcement.shouldSendHome("com.game", emptySet(), limits) { 30 * 60_000L })
        assertFalse(Enforcement.shouldSendHome("com.game", emptySet(), limits) { 30 * 60_000L - 1 })
    }

    @Test
    fun an_app_without_rules_stays_and_its_usage_is_never_queried() {
        assertFalse(Enforcement.shouldSendHome("com.notes", setOf("com.video"), limits, neverAsked))
    }

    @Test
    fun device_owner_suspends_blocked_apps_and_those_past_their_limit() {
        val rules = mapOf("com.game" to 30, "com.chat" to 60)
        val used = mapOf("com.game" to 30 * 60_000L, "com.chat" to 60 * 60_000L - 1)
        assertEquals(
            setOf("com.video", "com.game"),
            Enforcement.toSuspend(setOf("com.video"), rules, canCount = true) { used.getValue(it) },
        )
    }

    @Test
    fun without_counting_every_app_with_a_limit_is_suspended_unasked() {
        // Accessibility off: nothing would stop them at their limit.
        assertEquals(
            setOf("com.video", "com.game"),
            Enforcement.toSuspend(setOf("com.video"), limits, canCount = false, neverAsked),
        )
    }

    @Test
    fun no_rules_suspend_nothing() {
        assertEquals(emptySet<String>(), Enforcement.toSuspend(emptySet(), emptyMap(), canCount = false, neverAsked))
    }
}
