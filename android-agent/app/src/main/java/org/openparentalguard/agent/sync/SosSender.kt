package org.openparentalguard.agent.sync

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import android.telephony.SmsManager
import android.util.Log
import androidx.core.content.ContextCompat
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.UUID
import org.json.JSONArray
import org.json.JSONObject
import uniffi.opg_core.smsText
import uniffi.opg_core.sosAllowed

/**
 * Queues SOS alerts until the dashboard takes them, and texts the parent's
 * emergency number when data cannot get through. The queue lives in prefs as
 * JSON so a killed process does not lose an attempt.
 */
object SosSender {
    private const val PREFS = "sos_state"
    private const val QUEUE = "queue"
    private const val LAST_MS = "last_ms"
    private const val TAG = "Sos"

    /** One queued SOS. [sms] is true once the fallback text was handed to the radio. */
    data class Alert(
        val id: String,
        val timeMs: Long,
        val lat: Double?,
        val lon: Double?,
        val sms: Boolean = false,
    )

    /**
     * Records a press. Returns false inside the shared 60 s cooldown, so a
     * repeated tap neither floods the dashboard nor the SMS number.
     */
    @Synchronized
    fun press(context: Context): Boolean {
        val app = context.applicationContext
        val prefs = app.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        val now = System.currentTimeMillis()
        if (!sosAllowed(prefs.getLong(LAST_MS, 0).toULong(), now.toULong())) return false
        val fix = LocationTracker.lastFix
        val queue = pending(app)
        queue.add(Alert(UUID.randomUUID().toString(), now, fix?.lat, fix?.lon))
        prefs.edit().putLong(LAST_MS, now).putString(QUEUE, queueJson(queue)).commit()
        return true
    }

    /** Alerts not yet handed over, oldest first. */
    fun pending(context: Context): MutableList<Alert> {
        val raw = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            .getString(QUEUE, null) ?: return mutableListOf()
        return try {
            val arr = JSONArray(raw)
            (0 until arr.length()).map {
                val obj = arr.getJSONObject(it)
                Alert(
                    obj.getString("id"),
                    obj.getLong("time"),
                    if (obj.isNull("lat")) null else obj.getDouble("lat"),
                    if (obj.isNull("lon")) null else obj.getDouble("lon"),
                    obj.optBoolean("sms", false),
                )
            }.toMutableList()
        } catch (e: Exception) {
            Log.w(TAG, "Unreadable SOS queue; dropping it", e)
            mutableListOf()
        }
    }

    /** Drops the first [count] alerts once the dashboard accepted them. */
    @Synchronized
    fun delivered(context: Context, count: Int) {
        if (count <= 0) return
        val queue = pending(context)
        repeat(minOf(count, queue.size)) { queue.removeAt(0) }
        save(context, queue)
    }

    /**
     * Texts the emergency number for the oldest alert that has not had a text
     * yet. Returns true when the SMS was handed to the radio. The caller must
     * hold SEND_SMS.
     */
    @Synchronized
    fun sendSmsFallback(context: Context): Boolean {
        val app = context.applicationContext
        val number = RulesStore.emergencyContact
        if (number.isEmpty()) return false
        if (ContextCompat.checkSelfPermission(app, Manifest.permission.SEND_SMS) !=
            PackageManager.PERMISSION_GRANTED
        ) {
            return false
        }
        val queue = pending(app)
        val alert = queue.firstOrNull { !it.sms } ?: return false
        val label = SimpleDateFormat("HH:mm", Locale.getDefault()).format(Date(alert.timeMs))
        return try {
            smsManager(app).sendTextMessage(number, null, smsText(Build.MODEL, label), null, null)
            queue[queue.indexOf(alert)] = alert.copy(sms = true)
            save(app, queue)
            true
        } catch (e: Exception) {
            // No radio or a refused message: the alert stays queued for the next try.
            Log.w(TAG, "SOS SMS failed", e)
            false
        }
    }

    private fun smsManager(context: Context): SmsManager =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            context.getSystemService(SmsManager::class.java)
        } else {
            @Suppress("DEPRECATION")
            SmsManager.getDefault()
        }

    private fun save(context: Context, queue: List<Alert>) {
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit()
            .putString(QUEUE, queueJson(queue)).apply()
    }

    /** Forgets the queue and cooldown after the parent unpaired the phone. */
    @Synchronized
    fun clear(context: Context) {
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().clear().commit()
    }

    private fun queueJson(queue: List<Alert>): String =
        JSONArray().apply {
            queue.forEach {
                put(
                    JSONObject().put("id", it.id).put("time", it.timeMs)
                        .put("lat", it.lat ?: JSONObject.NULL)
                        .put("lon", it.lon ?: JSONObject.NULL)
                        .put("sms", it.sms),
                )
            }
        }.toString()
}
