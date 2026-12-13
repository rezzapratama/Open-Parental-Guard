package org.openparentalguard.agent

import org.junit.Assert.assertEquals
import org.junit.Test
import org.openparentalguard.agent.sync.ForegroundTime.Usage
import org.openparentalguard.agent.sync.UsageLedger
import org.openparentalguard.agent.sync.UsageLedger.State

class UsageLedgerTest {
    private val day = 1_000_000L
    private val none = Usage(emptyMap(), 0L)

    private fun ticks(vararg screens: Pair<Long, Set<String>>, dayStart: Long = day): Usage =
        screens.fold(State(0L, 0L, emptySet(), none)) { s, (t, apps) -> UsageLedger.advance(s, t, apps, dayStart) }.usage

    @Test
    fun what_was_on_screen_at_one_look_counts_until_the_next() {
        val usage = ticks(day + 0 to setOf("a", "b"), day + 15_000 to setOf("a", "b"), day + 30_000 to setOf("a"), day + 45_000 to setOf("c"), day + 50_000 to emptySet())
        // Split screen: both apps count, screen time once.
        assertEquals(Usage(mapOf("a" to 45_000L, "b" to 30_000L, "c" to 5_000L), 50_000L), usage)
    }

    @Test
    fun a_sleep_between_sessions_counts_nothing_and_short_sessions_count_whole() {
        // Screen off after 10 s; asleep (no tick); on at the lock screen, unlocked into "a"
        // for 18 s with one tick in between, then off again.
        val usage = ticks(day + 0 to setOf("a"), day + 10_000 to emptySet(), day + 600_000 to emptySet(),
            day + 605_000 to setOf("a"), day + 620_000 to setOf("a"), day + 623_000 to emptySet())
        assertEquals(Usage(mapOf("a" to 28_000L), 28_000L), usage)
    }

    @Test
    fun sessions_count_their_real_length_on_average_whatever_their_timing() {
        // A 5 s and a 40 s session that no switch announces, starting at every second of a
        // tick: the 15 s tick sees the 5 s one only a third of the time, yet it must not lose it.
        for (length in listOf(5_000L, 40_000L)) {
            val total = (0L until 15_000L step 1_000L).sumOf { start ->
                val at = day + 60_000 // clear of midnight, which clips the half before it
                val screens = (-1L..5L).map { k -> at + k * 15_000 to if (k * 15_000 - start in 0 until length) setOf("a") else emptySet() }
                ticks(*screens.toTypedArray()).perApp["a"] ?: 0L
            }
            assertEquals(length * 15, total)
        }
    }

    @Test
    fun screen_time_counts_while_any_app_is_on_screen() {
        // A different app at each tick: the screen was on the whole time.
        val usage = ticks(day + 0 to setOf("a"), day + 15_000 to setOf("b"), day + 30_000 to setOf("a"), day + 45_000 to emptySet())
        assertEquals(45_000L, usage.screenTime)
    }

    @Test
    fun a_gap_longer_than_two_ticks_counts_nothing() {
        // A restart or a power loss in between: the agent can't tell the app stayed on screen.
        val usage = ticks(day + 0 to setOf("a"), day + 15_000 to setOf("a"), day + 300_000 to setOf("a"), day + 315_000 to setOf("a"))
        assertEquals(Usage(mapOf("a" to 30_000L), 30_000L), usage)
    }

    @Test
    fun a_new_day_starts_from_zero_and_counts_only_after_midnight() {
        val yesterday = ticks(day - 20_000 to setOf("a"), day - 5_000 to setOf("a"), dayStart = day - 86_400_000)
        val s = State(day - 86_400_000, day - 5_000, setOf("a"), yesterday)
        assertEquals(Usage(mapOf("a" to 10_000L), 10_000L), UsageLedger.advance(s, day + 10_000, setOf("a"), day).usage)
    }

    @Test
    fun the_larger_count_wins_per_app_and_for_screen_time() {
        val events = Usage(mapOf("a" to 5L, "b" to 9L), 12L)
        val ledger = Usage(mapOf("a" to 7L, "c" to 1L), 8L)
        assertEquals(Usage(mapOf("a" to 7L, "b" to 9L, "c" to 1L), 12L), events.atLeast(ledger))
    }
}
