package org.openparentalguard.agent.sync

import android.content.Context
import android.util.Log
import org.json.JSONObject
import uniffi.opg_core.RecordInput
import uniffi.opg_core.RecordKind

/**
 * Isi notifikasi, disimpan lokal dan terenkripsi oleh `opg-core` Storage.
 *
 * Hanya dibuat saat opsi akses isi pesan aktif. Isi dihapus setelah 30 hari,
 * saat opsi dimatikan, atau saat perangkat dilepas.
 */
object NotificationContentStore {
    private const val TAG = "NotificationContentStore"
    private const val DEVICE_ID = "android"
    const val RETENTION_MS = 30L * 24 * 60 * 60 * 1000
    const val MAX_TEXT_CHARS = 2048
    const val MAX_ENTRIES = 200
    private const val QUERY_LIMIT = 1000u

    /** Id permintaan untuk satu notifikasi. Dipakai dashboard untuk meminta isi. */
    fun recordId(packageName: String, timeMs: Long): String = "ntf:$packageName:$timeMs"

    /**
     * Menyimpan satu isi notifikasi bila opsi aktif. Mengembalikan id record,
     * atau null bila ditolak.
     */
    fun capture(
        context: Context,
        packageName: String,
        title: String,
        text: String,
        timeMs: Long = System.currentTimeMillis(),
    ): String? {
        if (!RulesStore.messageContentConsent) return null
        val body = listOf(title.trim(), text.trim()).filter { it.isNotEmpty() }
            .joinToString("\n").take(MAX_TEXT_CHARS)
        if (body.isEmpty()) return null
        val storage = RulesStore.sharedStorage(context) ?: return null
        val id = recordId(packageName, timeMs)
        val payload = JSONObject()
            .put("package", packageName)
            .put("time_ms", timeMs)
            .put("body", body)
        return try {
            storage.append(RecordInput(id, RecordKind.NOTIFICATION_RECORD, DEVICE_ID, timeMs.toULong(), payload.toString()))
            prune(context, timeMs)
            id
        } catch (e: Exception) {
            Log.w(TAG, "Cannot store notification content", e)
            null
        }
    }

    /** Membaca isi satu notifikasi. Mengembalikan null bila tidak ada. */
    fun read(context: Context, id: String): String? {
        val storage = RulesStore.sharedStorage(context) ?: return null
        val records = try {
            storage.query(RecordKind.NOTIFICATION_RECORD, 0u, ULong.MAX_VALUE, QUERY_LIMIT, 0u)
        } catch (e: Exception) {
            Log.w(TAG, "Cannot read notification content", e)
            return null
        }
        val record = records.firstOrNull { it.id == id } ?: return null
        return try {
            JSONObject(record.payloadJson).optString("body").ifEmpty { null }
        } catch (e: Exception) {
            null
        }
    }

    /** Menghapus isi yang lebih tua dari 30 hari dan kelebihan entri. */
    fun prune(context: Context, nowMs: Long = System.currentTimeMillis()): Int {
        val storage = RulesStore.sharedStorage(context) ?: return 0
        val records = try {
            storage.query(RecordKind.NOTIFICATION_RECORD, 0u, nowMs.toULong(), QUERY_LIMIT, 0u)
        } catch (e: Exception) {
            Log.w(TAG, "Cannot read notification content", e)
            return 0
        }
        var removed = 0
        val kept = records.filter { record ->
            val expired = nowMs - record.occurredAtMs.toLong() >= RETENTION_MS
            if (expired && storage.delete(record.id)) {
                removed++
                false
            } else {
                !expired
            }
        }
        val excess = kept.size - MAX_ENTRIES
        if (excess > 0) {
            for (record in kept.sortedBy { it.occurredAtMs }.take(excess)) {
                if (storage.delete(record.id)) removed++
            }
        }
        return removed
    }

    /** Menghapus semua isi notifikasi. Dipakai saat opsi mati atau perangkat dilepas. */
    fun deleteAll(context: Context): Int {
        val storage = RulesStore.sharedStorage(context) ?: return 0
        val records = try {
            storage.query(RecordKind.NOTIFICATION_RECORD, 0u, ULong.MAX_VALUE, QUERY_LIMIT, 0u)
        } catch (e: Exception) {
            return 0
        }
        var removed = 0
        for (record in records) {
            if (storage.delete(record.id)) removed++
        }
        return removed
    }
}
