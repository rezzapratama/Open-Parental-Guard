package org.openparentalguard.agent.sync

import android.content.Context
import uniffi.opg_core.VisitQueue
import uniffi.opg_core.WebVisit

/**
 * Aggregated domain visits waiting for the dashboard. Kept as one JSON blob in
 * prefs; opg-core owns the aggregation and the 500 domain cap. Visits are only
 * recorded while the parent has both web and history on.
 */
object DomainHistoryStore {
    private const val PREFS = "domain_history"
    private const val QUEUE = "queue"

    @Volatile private var queue: VisitQueue? = null

    @Synchronized
    private fun queue(context: Context): VisitQueue {
        queue?.let { return it }
        val made = VisitQueue()
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getString(QUEUE, null)?.let {
            made.loadJson(it)
        }
        queue = made
        return made
    }

    /** Records one lookup; a no-op unless web and history are on. */
    fun record(context: Context, domain: String, timeMs: Long) {
        val caps = RulesStore.capabilities
        if (!caps.web || !caps.webHistory) return
        val app = context.applicationContext
        synchronized(this) {
            val visits = queue(app)
            visits.record(domain, timeMs.toULong())
            save(app, visits)
        }
    }

    /** Visits not yet accepted by the dashboard. */
    fun pending(context: Context): List<WebVisit> = synchronized(this) { queue(context).visits() }

    /** Drops everything after the dashboard answered 200. */
    @Synchronized
    fun delivered(context: Context) {
        val visits = queue(context)
        visits.clear()
        save(context, visits)
    }

    private fun save(context: Context, visits: VisitQueue) {
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit()
            .putString(QUEUE, visits.toJson()).apply()
    }
}
