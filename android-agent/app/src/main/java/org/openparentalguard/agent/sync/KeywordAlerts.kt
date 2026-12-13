package org.openparentalguard.agent.sync

import android.content.Context
import android.util.Log
import org.json.JSONException
import org.openparentalguard.agent.sync.KeywordAlert.Companion.KIND_SEEN
import org.openparentalguard.agent.sync.KeywordAlert.Companion.KIND_TYPED

private const val PREFS_NAME = "keyword_alerts"
private const val KEY_PENDING = "pending"
private const val TAG = "KeywordAlerts"

// Oldest dropped beyond this while the dashboard is unreachable.
private const val MAX_PENDING = 200

// A word that stays on screen would otherwise alert on every screen change.
private const val REPEAT_COOLDOWN_MS = 10 * 60_000L

/**
 * Holds back a repeat of the same word in the same app within [cooldownMs].
 * A typed word also holds back its "seen" echo (the sent message appearing on
 * screen); a seen word does not hold back typing it. Every SMS is its own event.
 * Pure, so it is JVM-tested (KeywordTest).
 */
class AlertThrottle(private val cooldownMs: Long) {
    private val lastAlerted = HashMap<Triple<String, String, String>, Long>()

    fun admit(alert: KeywordAlert): Boolean {
        if (alert.kind != KIND_TYPED && alert.kind != KIND_SEEN) return true
        val key = Triple(alert.keyword, alert.app, alert.kind)
        val last = lastAlerted[key]
        if (last != null && alert.timeMs - last < cooldownMs) return false
        lastAlerted[key] = alert.timeMs
        if (alert.kind == KIND_TYPED) lastAlerted[Triple(alert.keyword, alert.app, KIND_SEEN)] = alert.timeMs
        return true
    }
}

/**
 * Alerts waiting for the next status push. Kept in SharedPreferences, so ones
 * raised while the phone is away from the dashboard survive a process restart.
 */
object KeywordAlerts {
    private val lock = Any()
    private val throttle = AlertThrottle(REPEAT_COOLDOWN_MS)

    /** Called from the accessibility service (main thread) and the sync thread. */
    fun report(context: Context, found: List<KeywordAlert>) {
        synchronized(lock) {
            val fresh = found.filter(throttle::admit)
            if (fresh.isNotEmpty()) save(context, (load(context) + fresh).takeLast(MAX_PENDING))
        }
    }

    fun pending(context: Context): List<KeywordAlert> = synchronized(lock) { load(context) }

    /** Drops what the dashboard accepted; alerts raised meanwhile stay queued. */
    fun delivered(context: Context, sent: List<KeywordAlert>) {
        if (sent.isEmpty()) return
        synchronized(lock) {
            val gone = sent.toSet()
            save(context, load(context).filterNot { it in gone })
        }
    }

    private fun prefs(context: Context) = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)

    private fun load(context: Context): List<KeywordAlert> {
        val json = prefs(context).getString(KEY_PENDING, null) ?: return emptyList()
        return try {
            SyncProtocol.parseKeywordAlerts(json)
        } catch (e: JSONException) {
            Log.w(TAG, "Dropping an unreadable alert queue", e) // better than failing every push
            emptyList()
        }
    }

    private fun save(context: Context, alerts: List<KeywordAlert>) {
        prefs(context).edit().putString(KEY_PENDING, SyncProtocol.keywordAlertsJson(alerts).toString()).apply()
    }
}
