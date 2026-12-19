package org.openparentalguard.agent

import org.junit.Assert.assertEquals
import org.junit.Test
import org.openparentalguard.agent.sync.DeviceOwnerTier

class DeviceOwnerTierTest {
    @Test
    fun a_refused_app_is_not_recorded_as_paused() {
        val plan = DeviceOwnerTier.planSuspension(
            wanted = setOf("a", "b"),
            before = emptySet(),
            isSuspended = { false },
            refuse = { ask ->
                assertEquals(setOf("a", "b"), ask)
                setOf("b")
            },
        )
        assertEquals(setOf("a"), plan.paused)
        assertEquals(setOf("b"), plan.refused)
    }

    @Test
    fun an_app_a_rule_still_wants_is_never_lifted() {
        val plan = DeviceOwnerTier.planSuspension(
            wanted = setOf("a"),
            before = setOf("a", "old"),
            isSuspended = { it == "a" },
            refuse = { emptySet() },
        )
        assertEquals(emptySet<String>(), plan.ask)
        assertEquals(setOf("old"), plan.lift)
        assertEquals(setOf("a"), plan.paused)
    }

    @Test
    fun already_suspended_apps_are_not_asked_again() {
        var asked: Set<String>? = null
        DeviceOwnerTier.planSuspension(
            wanted = setOf("a", "b"),
            before = emptySet(),
            isSuspended = { it == "a" },
            refuse = { ask ->
                asked = ask
                emptySet()
            },
        )
        assertEquals(setOf("b"), asked)
    }
}
