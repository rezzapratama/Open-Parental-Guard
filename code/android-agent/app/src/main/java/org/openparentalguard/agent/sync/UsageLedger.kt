package org.openparentalguard.agent.sync

import android.content.Context

/**
 * The agent's own count of today's foreground time. AppMonitorAccessibilityService looks at
 * the screen on every app switch, window change, screen on, off and unlock, and every 15 s
 * besides. Android
 * writes usage events to disk only every 20 minutes and on an orderly shutdown, so a forced
 * restart or power loss erases up to 20 minutes of them, and with Usage Access switched off
 * it reports nothing. UsageStatsReader takes the larger of the two, so a time limit holds
 * through both; this count loses at most the 15 s before a restart.
 */
object UsageLedger {
    /** Today ([day] = local midnight) so far, and what was on screen at the last tick ([at]). */
    data class State(val day: Long, val at: Long, val onScreen: Set<String>, val usage: ForegroundTime.Usage)

    private const val PREFS = "usage_ledger"
    private const val MAX_GAP_MS = 30_000L // two ticks: a longer gap (restart, power loss) counts nothing

    /**
     * Pure (JVM-tested). What was on screen at the last look stayed there until this one: every
     * switch and screen change is a look, and the 15 s tick catches what none announces. After
     * a gap longer than two ticks (a restart, a power loss) nothing is vouched for.
     */
    fun advance(s: State, now: Long, onScreen: Set<String>, dayStart: Long): State {
        val today = if (s.day == dayStart) s.usage else ForegroundTime.Usage(emptyMap(), 0L)
        val ms = now - maxOf(s.at, dayStart) // only the part after midnight counts for today
        if (s.onScreen.isEmpty() || now - s.at !in 1..MAX_GAP_MS || ms <= 0) return State(dayStart, now, onScreen, today)
        val perApp = today.perApp + s.onScreen.associateWith { (today.perApp[it] ?: 0L) + ms }
        return State(dayStart, now, onScreen, ForegroundTime.Usage(perApp, today.screenTime + ms))
    }

    // Synchronized with today(): looks come from two threads, and a read must never pair one
    // day's date with another day's counts.
    @Synchronized
    fun tick(context: Context, onScreen: Collection<String>) {
        val now = System.currentTimeMillis()
        val next = advance(load(context), now, onScreen.toSet(), startOfDay(now))
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit()
            .putLong("day", next.day).putLong("at", next.at)
            .putString("on_screen", next.onScreen.joinToString(","))
            .putLong("screen", next.usage.screenTime)
            .putString("apps", next.usage.perApp.entries.joinToString(",") { "${it.key}=${it.value}" })
            .apply()
    }

    /** Today's count; nothing if the last tick was on an earlier day. */
    @Synchronized
    fun today(context: Context, dayStart: Long): ForegroundTime.Usage {
        val s = load(context)
        return if (s.day == dayStart) s.usage else ForegroundTime.Usage(emptyMap(), 0L)
    }

    private fun load(context: Context): State {
        val p = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        val apps = p.getString("apps", null).orEmpty().split(',').mapNotNull {
            val (pkg, ms) = it.split('=').takeIf { kv -> kv.size == 2 } ?: return@mapNotNull null
            ms.toLongOrNull()?.let { v -> pkg to v }
        }.toMap()
        val onScreen = p.getString("on_screen", null).orEmpty().split(',').filter { it.isNotEmpty() }.toSet()
        return State(p.getLong("day", 0L), p.getLong("at", 0L), onScreen, ForegroundTime.Usage(apps, p.getLong("screen", 0L)))
    }
}
