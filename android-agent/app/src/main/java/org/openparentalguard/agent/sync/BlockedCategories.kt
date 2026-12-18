package org.openparentalguard.agent.sync

import android.content.Context
import org.json.JSONObject
import uniffi.opg_core.categoryOf

/**
 * Hitungan blokir per kategori, menunggu dikirim ke orang tua.
 *
 * Hanya nama kategori aman yang disimpan. URL, domain, dan isi layar tidak
 * pernah masuk ke sini.
 */
object BlockedCategories {
    private const val PREFS = "blocked_categories"
    private const val COUNTS = "counts"

    /** Menambah satu blokir untuk kategori [reason]. Alasan tidak aman diabaikan. */
    @Synchronized
    fun record(context: Context, reason: String) {
        val category = categoryOf(reason) ?: return
        val counts = pending(context)
        counts[category] = (counts[category] ?: 0) + 1
        save(context, counts)
    }

    /** Hitungan yang belum diterima dashboard. */
    fun pending(context: Context): MutableMap<String, Int> {
        val raw = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            .getString(COUNTS, null) ?: return mutableMapOf()
        return try {
            val obj = JSONObject(raw)
            obj.keys().asSequence().associateWith { obj.optInt(it) }.toMutableMap()
        } catch (e: Exception) {
            mutableMapOf()
        }
    }

    /** Mengurangi hitungan yang sudah terkirim; blokir baru selama kirim tetap ada. */
    @Synchronized
    fun delivered(context: Context, sent: Map<String, Int>) {
        val counts = pending(context)
        for ((category, count) in sent) {
            val left = (counts[category] ?: 0) - count
            if (left > 0) counts[category] = left else counts.remove(category)
        }
        save(context, counts)
    }

    @Synchronized
    fun clear(context: Context) {
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().clear().commit()
    }

    private fun save(context: Context, counts: Map<String, Int>) {
        val obj = JSONObject()
        for ((category, count) in counts) obj.put(category, count)
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit()
            .putString(COUNTS, obj.toString()).apply()
    }
}
