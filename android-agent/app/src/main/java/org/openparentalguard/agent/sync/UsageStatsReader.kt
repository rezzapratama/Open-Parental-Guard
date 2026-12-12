package org.openparentalguard.agent.sync

import android.app.usage.UsageEvents
import android.app.usage.UsageStatsManager
import android.content.Context
import android.os.Build
import java.util.Calendar

/**
 * Reads real screen-time data via UsageStatsManager. Requires the user to
 * grant "Usage Access" manually in Settings (PACKAGE_USAGE_STATS cannot be
 * granted at install time); with it ungranted this just reports 0.
 */
object UsageStatsReader {
    /** Screen time since midnight: time with any app on screen, counted once. */
    fun todayTotalForegroundMs(context: Context): Long = today(context).screenTime

    /** Foreground ms for a single package since midnight (0 if ungranted/unknown). */
    fun todayForegroundMs(context: Context, packageName: String): Long = today(context).perApp[packageName] ?: 0L

    /**
     * Per-package foreground ms over the last 7 days, from UsageStatsManager's own
     * retained history (no on-device DB, and offline days aren't lost — the OS
     * keeps ~7 days). A single aggregate query over the whole week, so each app is
     * counted once; summing per-day ranges would double-count buckets that span
     * days. Empty if Usage Access is ungranted.
     */
    fun last7DaysUsage(context: Context): Map<String, Long> {
        val usm = context.getSystemService(Context.USAGE_STATS_SERVICE) as? UsageStatsManager
            ?: return emptyMap()
        val weekStart = Calendar.getInstance().apply {
            add(Calendar.DAY_OF_YEAR, -6)
            set(Calendar.HOUR_OF_DAY, 0)
            set(Calendar.MINUTE, 0)
            set(Calendar.SECOND, 0)
            set(Calendar.MILLISECOND, 0)
        }.timeInMillis
        return usm.queryAndAggregateUsageStats(weekStart, System.currentTimeMillis())
            .filterValues { it.totalTimeInForeground > 0 }
            .mapValues { it.value.totalTimeInForeground }
    }

    /** Foreground time since local midnight: the usage events' count, or the agent's own if larger. */
    fun today(context: Context): ForegroundTime.Usage {
        val now = System.currentTimeMillis()
        val startOfDay = startOfDay(now)
        return fromEvents(context, now, startOfDay).atLeast(UsageLedger.today(context, startOfDay))
    }

    /** Foreground time from the usage events (nothing if ungranted). */
    private fun fromEvents(context: Context, now: Long, startOfDay: Long): ForegroundTime.Usage {
        val none = ForegroundTime.Usage(emptyMap(), 0L)
        val usm = context.getSystemService(Context.USAGE_STATS_SERVICE) as? UsageStatsManager ?: return none
        val stream = try {
            // From a day earlier, so an app on screen since before midnight is counted from
            // midnight (Android 8-9 write nothing for it at midnight). of() clips to today.
            usm.queryEvents(startOfDay - DAY_MS, now)
        } catch (e: SecurityException) {
            null // some builds throw instead of returning nothing when Usage Access is off
        } ?: return none
        val events = ArrayList<ForegroundTime.Event>()
        val e = UsageEvents.Event()
        while (stream.getNextEvent(e)) {
            if (e.eventType in ForegroundTime.TYPES) {
                events += ForegroundTime.Event(e.packageName.orEmpty(), e.className.orEmpty(), e.eventType, e.timeStamp)
            }
        }
        // Before Android 10 one activity is resumed at a time, and nothing marks a power loss.
        return ForegroundTime.of(events, startOfDay, now, singleResumed = Build.VERSION.SDK_INT < Build.VERSION_CODES.Q)
    }

    private const val DAY_MS = 24L * 60 * 60 * 1000
}

/** Local midnight of the day [now] falls in. */
fun startOfDay(now: Long): Long = Calendar.getInstance().apply {
    timeInMillis = now
    set(Calendar.HOUR_OF_DAY, 0)
    set(Calendar.MINUTE, 0)
    set(Calendar.SECOND, 0)
    set(Calendar.MILLISECOND, 0)
}.timeInMillis
