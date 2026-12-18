package org.openparentalguard.agent.sync

import android.content.Context
import uniffi.opg_core.NotificationMeta
import uniffi.opg_core.NotificationQueue

/**
 * Pending per-package notification counts. The aggregation lives in Rust
 * ([NotificationQueue]); prefs only hold its small JSON state.
 */
object NotificationMetaStore {
    private const val PREFS = "notification_meta"
    private const val KEY = "queue"
    private var queue: NotificationQueue? = null

    @Synchronized
    private fun queue(context: Context): NotificationQueue {
        queue?.let { return it }
        val loaded = NotificationQueue()
        loaded.loadJson(context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getString(KEY, null) ?: "")
        queue = loaded
        return loaded
    }

    /** One more notification from [packageName]; only [muted] is read from it. */
    fun record(context: Context, packageName: String, muted: Boolean, nowMs: Long = System.currentTimeMillis()) {
        val app = context.applicationContext
        synchronized(this) {
            val q = queue(app)
            if (q.record(packageName, muted, nowMs.toULong())) save(app, q)
        }
    }

    fun pending(context: Context): List<NotificationMeta> = synchronized(this) { queue(context).entries() }

    /** Called after the dashboard took the summary. */
    fun delivered(context: Context) {
        val app = context.applicationContext
        synchronized(this) {
            val q = queue(app)
            q.clear()
            save(app, q)
        }
    }

    /** Capability off: nothing waits for delivery. */
    fun clear(context: Context) = delivered(context)

    private fun save(context: Context, q: NotificationQueue) {
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().putString(KEY, q.toJson()).apply()
    }
}
