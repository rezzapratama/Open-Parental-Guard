package org.openparentalguard.agent.sync

/**
 * Foreground time inside [from, to], from the OS's usage events. Pure (JVM-tested
 * in ForegroundTimeTest). Summing UsageStats buckets instead counted time twice:
 * the buckets don't start at local midnight and several cover one day.
 */
object ForegroundTime {
    const val RESUMED = 1 // UsageEvents.Event.ACTIVITY_RESUMED, formerly MOVE_TO_FOREGROUND
    const val PAUSED = 2 // ACTIVITY_PAUSED, formerly MOVE_TO_BACKGROUND
    const val SCREEN_OFF = 16 // SCREEN_NON_INTERACTIVE, API 28+
    const val STOPPED = 23 // ACTIVITY_STOPPED, API 29+: the only event when a resumed app's process is killed
    const val DEVICE_SHUTDOWN = 26 // API 29+
    const val DEVICE_STARTUP = 27 // API 29+
    val TYPES = setOf(RESUMED, PAUSED, SCREEN_OFF, STOPPED, DEVICE_SHUTDOWN, DEVICE_STARTUP)

    data class Event(val pkg: String, val cls: String, val type: Int, val timeMs: Long)

    /** [perApp] counts apps on screen together (split screen) each; [screenTime] counts that time once. */
    data class Usage(val perApp: Map<String, Long>, val screenTime: Long) {
        /** The larger count per app and for screen time. */
        fun atLeast(other: Usage) = Usage(
            (perApp.keys + other.perApp.keys).associateWith { maxOf(perApp[it] ?: 0L, other.perApp[it] ?: 0L) },
            maxOf(screenTime, other.screenTime),
        )
    }

    /** [singleResumed]: one resume ends every other app's session (before Android 10, when a lost pause is common). */
    fun of(events: List<Event>, from: Long, to: Long, singleResumed: Boolean = false): Usage {
        val sessions = HashMap<String, MutableList<LongRange>>()
        val onScreen = HashMap<String, MutableSet<String>>() // app -> its resumed activities ("" = re-reported)
        val openSince = HashMap<String, Long>()
        val seen = HashSet<String>()
        fun add(pkg: String, start: Long, end: Long) {
            val s = maxOf(start, from)
            val e = minOf(end, to)
            if (e > s) sessions.getOrPut(pkg) { mutableListOf() } += s until e
        }
        fun close(pkg: String, at: Long) {
            onScreen.remove(pkg)
            openSince.remove(pkg)?.let { add(pkg, it, at) }
        }
        fun closeAll(at: Long) = openSince.keys.toList().forEach { close(it, at) }
        var previous = from
        for (e in events) {
            when (e.type) {
                RESUMED -> {
                    // Without a class it is the OS re-reporting what it believes is on screen, which
                    // can be an activity that died long ago: trust it only as the carry-over from
                    // before the window began, never to reopen an app seen since.
                    if (e.cls.isNotEmpty() || e.pkg !in seen) {
                        if (singleResumed) openSince.keys.filter { it != e.pkg }.forEach { close(it, e.timeMs) }
                        val activities = onScreen.getOrPut(e.pkg) { mutableSetOf() }
                        if (activities.isEmpty()) openSince[e.pkg] = e.timeMs
                        activities += e.cls // one app's activities on screen together count once
                    }
                    seen += e.pkg
                }
                PAUSED, STOPPED -> {
                    val activities = onScreen[e.pkg]
                    if (activities != null) {
                        // The page an app just left stops after its next page resumed: that ends nothing.
                        activities.remove(e.cls)
                        activities.remove("")
                        if (activities.isEmpty()) close(e.pkg, e.timeMs)
                    } else if (e.type == PAUSED && e.pkg !in seen) {
                        add(e.pkg, from, e.timeMs) // on screen since before the window began
                    }
                    seen += e.pkg
                }
                SCREEN_OFF, DEVICE_SHUTDOWN -> closeAll(e.timeMs)
                // Android 10+ logs a shutdown at its last save to disk before every startup, a power
                // loss included (UsageLedger covers what that loses); without one, the phone was off
                // since the last thing it logged.
                DEVICE_STARTUP -> closeAll(previous)
            }
            previous = e.timeMs
        }
        openSince.forEach { (pkg, start) -> add(pkg, start, to) }
        return Usage(sessions.mapValues { (_, s) -> s.sumOf { it.last + 1 - it.first } }, union(sessions.values.flatten()))
    }

    private fun union(ranges: List<LongRange>): Long {
        var total = 0L
        var end = Long.MIN_VALUE
        for (r in ranges.sortedBy { it.first }) {
            val start = maxOf(r.first, end)
            val stop = r.last + 1
            if (stop > start) total += stop - start
            end = maxOf(end, stop)
        }
        return total
    }
}
