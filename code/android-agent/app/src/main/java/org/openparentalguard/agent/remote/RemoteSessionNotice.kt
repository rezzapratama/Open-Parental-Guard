package org.openparentalguard.agent.remote

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.content.Context
import android.util.Log

/**
 * Shows the child that a remote camera session is running, and which camera.
 * Short-lived: shown while one still is captured, then removed.
 */
object RemoteSessionNotice {
    private const val CHANNEL_ID = "remote_session"
    private const val NOTIFICATION_ID = 2
    private const val TAG = "RemoteSessionNotice"

    fun show(context: Context, kind: String) {
        val manager = context.getSystemService(NotificationManager::class.java)
        manager.createNotificationChannel(
            NotificationChannel(CHANNEL_ID, "Sesi jarak jauh", NotificationManager.IMPORTANCE_HIGH),
        )
        val camera = when (kind) {
            "camera_front" -> "kamera depan"
            "camera_back" -> "kamera belakang"
            "microphone" -> "mikrofon"
            else -> "layar"
        }
        val notification = Notification.Builder(context, CHANNEL_ID)
            .setContentTitle("Sesi jarak jauh aktif")
            .setContentText("Orang tua membuka $camera. Sesi berakhir otomatis.")
            .setSmallIcon(android.R.drawable.ic_menu_camera)
            .setOngoing(true)
            .build()
        try {
            manager.notify(NOTIFICATION_ID, notification)
        } catch (e: SecurityException) {
            Log.w(TAG, "Notification permission missing", e)
        }
    }

    fun hide(context: Context) {
        context.getSystemService(NotificationManager::class.java).cancel(NOTIFICATION_ID)
    }
}
