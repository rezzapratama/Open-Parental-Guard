package org.openparentalguard.agent.sync

import android.content.Context
import android.util.Log
import java.util.UUID
import org.json.JSONArray
import org.json.JSONObject

/**
 * Permintaan pengecualian dari anak, menunggu persetujuan orang tua.
 * Disimpan di prefs sebagai JSON agar tidak hilang saat proses dimatikan.
 */
object ExceptionRequests {
    private const val PREFS = "exception_requests"
    private const val QUEUE = "queue"
    private const val TAG = "ExceptionRequests"

    data class Request(
        val id: String,
        val packageName: String,
        val reason: String,
        val timeMs: Long,
    )

    /** Menyimpan permintaan baru. Permintaan ganda untuk paket dan alasan sama digabung. */
    @Synchronized
    fun add(context: Context, packageName: String, reason: String, nowMs: Long = System.currentTimeMillis()): Request {
        val queue = pending(context)
        val existing = queue.firstOrNull { it.packageName == packageName && it.reason == reason }
        if (existing != null) return existing
        val request = Request(UUID.randomUUID().toString(), packageName, reason, nowMs)
        queue.add(request)
        save(context, queue)
        return request
    }

    /** Permintaan yang belum diterima dashboard, terlama dahulu. */
    fun pending(context: Context): MutableList<Request> {
        val raw = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            .getString(QUEUE, null) ?: return mutableListOf()
        return try {
            val arr = JSONArray(raw)
            (0 until arr.length()).map {
                val obj = arr.getJSONObject(it)
                Request(
                    obj.getString("id"),
                    obj.getString("package"),
                    obj.getString("reason"),
                    obj.getLong("time_ms"),
                )
            }.toMutableList()
        } catch (e: Exception) {
            Log.w(TAG, "Unreadable exception request queue; dropping it", e)
            mutableListOf()
        }
    }

    /** Membuang yang sudah diterima dashboard; permintaan baru selama pengiriman tetap ada. */
    @Synchronized
    fun delivered(context: Context, sent: List<Request>) {
        val ids = sent.map { it.id }.toSet()
        save(context, pending(context).filterNot { it.id in ids })
    }

    /** Membersihkan antrean saat perangkat dilepas orang tua. */
    @Synchronized
    fun clear(context: Context) {
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().clear().commit()
    }

    private fun save(context: Context, queue: List<Request>) {
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit()
            .putString(QUEUE, queueJson(queue).toString()).apply()
    }

    fun queueJson(queue: List<Request>): JSONArray = JSONArray(
        queue.map {
            JSONObject().put("id", it.id).put("package", it.packageName)
                .put("reason", it.reason).put("time_ms", it.timeMs)
        },
    )
}
