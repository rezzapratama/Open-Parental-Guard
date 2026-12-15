package org.openparentalguard.agent.sync

import android.content.Context
import android.util.Log
import org.json.JSONArray
import org.json.JSONException
import org.json.JSONObject
import uniffi.opg_core.GeofenceEvaluator
import uniffi.opg_core.LocationFix as CoreLocationFix

/**
 * Zone presence and undelivered enter/exit events. The presence lives in prefs
 * as a small JSON state; events stay queued until the dashboard answers 200.
 * Evaluation is done by opg-core, so the hysteresis and seeding rules match
 * every platform.
 */
object GeofenceStore {
    private const val PREFS = "geofence_state"
    private const val STATE = "state"
    private const val PENDING = "pending"
    private const val TAG = "Geofence"

    @Volatile private var evaluator: GeofenceEvaluator? = null

    @Synchronized
    private fun evaluator(context: Context): GeofenceEvaluator? {
        evaluator?.let { return it }
        return try {
            val made = GeofenceEvaluator()
            context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getString(STATE, null)?.let {
                try {
                    made.loadStateJson(it)
                } catch (e: Exception) {
                    Log.w(TAG, "Unreadable geofence state; starting fresh", e)
                }
            }
            evaluator = made
            made
        } catch (e: Exception) {
            Log.w(TAG, "Geofence unavailable", e)
            null
        }
    }

    /** Evaluates one fix and queues any zone transitions for the next push. */
    @Synchronized
    fun evaluate(context: Context, fix: LocationFix) {
        val zones = RulesStore.zones
        if (zones.isEmpty()) return
        val app = context.applicationContext
        val made = evaluator(app) ?: return
        val transitions = try {
            made.evaluate(
                zones,
                CoreLocationFix(
                    fix.lat,
                    fix.lon,
                    fix.accuracyM,
                    fix.timeSec.toULong() * 1000uL,
                    fix.trusted,
                ),
            )
        } catch (e: Exception) {
            Log.w(TAG, "Geofence evaluation failed", e)
            return
        }
        val prefs = app.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        if (transitions.isNotEmpty()) {
            val pending = pending(app)
            transitions.forEach { pending.add(GeofenceEvent(it.zone, it.entered, it.timeMs.toLong())) }
            // Committed, not applied: the event must survive until the push.
            prefs.edit().putString(PENDING, pendingJson(pending)).commit()
        }
        prefs.edit().putString(STATE, made.stateJson()).apply()
    }

    /** Events not yet accepted by the dashboard, oldest first. */
    fun pending(context: Context): MutableList<GeofenceEvent> {
        val raw = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            .getString(PENDING, null) ?: return mutableListOf()
        return try {
            val arr = JSONArray(raw)
            (0 until arr.length()).map {
                val obj = arr.getJSONObject(it)
                GeofenceEvent(obj.getString("zone"), obj.getBoolean("entered"), obj.getLong("time"))
            }.toMutableList()
        } catch (e: JSONException) {
            Log.w(TAG, "Unreadable geofence queue; dropping it", e)
            mutableListOf()
        }
    }

    /** Drops the first [count] events once the dashboard accepted them. */
    @Synchronized
    fun delivered(context: Context, count: Int) {
        if (count <= 0) return
        val pending = pending(context)
        repeat(minOf(count, pending.size)) { pending.removeAt(0) }
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit()
            .putString(PENDING, pendingJson(pending)).apply()
    }

    /** Forgets presence and queue, e.g. after the parent unpaired the phone. */
    @Synchronized
    fun clear(context: Context) {
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().clear().commit()
        evaluator = null
    }

    private fun pendingJson(events: List<GeofenceEvent>): String =
        JSONArray().apply {
            events.forEach {
                put(JSONObject().put("zone", it.zone).put("entered", it.entered).put("time", it.timeMs))
            }
        }.toString()
}
