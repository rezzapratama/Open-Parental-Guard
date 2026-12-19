package org.openparentalguard.agent.sync

import android.content.Context
import org.json.JSONArray
import org.json.JSONObject

/**
 * Upaya blokir panggilan yang belum terkirim ke dashboard.
 * Hanya metadata yang disimpan; isi pesan tidak pernah masuk sini.
 */
object BlockedAttemptStore {
    private const val PREFS = "opg_blocked_attempts"
    private const val KEY = "pending"
    const val MAX_PENDING = 100

    fun record(context: Context, kind: String, number: String, action: String, nowMs: Long = System.currentTimeMillis()) {
        val app = context.applicationContext
        synchronized(this) {
            val list = pending(app).toMutableList()
            list.add(BlockedAttempt(kind, number, nowMs, action))
            while (list.size > MAX_PENDING) list.removeAt(0)
            save(app, list)
        }
    }

    fun pending(context: Context): List<BlockedAttempt> = synchronized(this) {
        val raw = prefs(context).getString(KEY, null) ?: return emptyList()
        try {
            val array = JSONArray(raw)
            (0 until array.length()).mapNotNull { i ->
                val o: JSONObject = array.optJSONObject(i) ?: return@mapNotNull null
                BlockedAttempt(
                    o.optString("kind"),
                    o.optString("number"),
                    o.optLong("time_ms"),
                    o.optString("action"),
                )
            }
        } catch (e: Exception) {
            emptyList()
        }
    }

    fun delivered(context: Context) {
        synchronized(this) { prefs(context).edit().remove(KEY).apply() }
    }

    private fun save(context: Context, list: List<BlockedAttempt>) {
        prefs(context).edit().putString(KEY, SyncProtocol.blockedAttemptsJson(list).toString()).apply()
    }

    private fun prefs(context: Context) =
        context.applicationContext.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
}
