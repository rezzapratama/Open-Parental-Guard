package org.openparentalguard.agent.service

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.Service
import android.content.Context
import android.content.Intent
import android.os.IBinder
import android.util.Log
import org.openparentalguard.agent.sync.Consent
import org.openparentalguard.agent.sync.RulesStore
import org.openparentalguard.agent.sync.SyncClient

/**
 * Foreground service wrapper so SyncClient's status/rules polling survives
 * Android backgrounding the app process. After a reboot BootReceiver starts it,
 * and so does the Accessibility service when it is on.
 */
class SyncForegroundService : Service() {
    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        try {
            startForeground(NOTIFICATION_ID, buildNotification(this))
        } catch (e: IllegalStateException) {
            // A refused start (ForegroundServiceStartNotAllowedException, API 31+) must not
            // crash this process: it also hosts the accessibility service that enforces every
            // rule, and that service keeps the process alive for the sync below anyway.
            Log.w(TAG, "Foreground start refused; syncing without it", e)
        }
        SyncClient.start(applicationContext)
        return START_STICKY
    }

    companion object {
        private const val TAG = "SyncForegroundService"
        // sec2: LOW, not MIN, so the notice keeps its status-bar icon. A new id, because a
        // channel's importance can't be raised once created; the old MIN one is removed.
        private const val CHANNEL_ID = "monitoring"
        private const val OLD_CHANNEL_ID = "sync"
        private const val NOTIFICATION_ID = 1

        /** Re-posts the notice after the parent turns monitoring on or off. */
        fun showNotice(context: Context) {
            context.getSystemService(NotificationManager::class.java).notify(NOTIFICATION_ID, buildNotification(context))
        }

        private fun buildNotification(context: Context): Notification {
            val manager = context.getSystemService(NotificationManager::class.java)
            manager.deleteNotificationChannel(OLD_CHANNEL_ID)
            manager.createNotificationChannel(
                NotificationChannel(CHANNEL_ID, "Parental monitoring notice", NotificationManager.IMPORTANCE_LOW)
            )
            val text = Consent.notice(RulesStore.capabilities)
            return Notification.Builder(context, CHANNEL_ID)
                .setContentTitle("Open Parental Guard is on")
                .setContentText(text)
                .setStyle(Notification.BigTextStyle().bigText(text))
                .setSmallIcon(android.R.drawable.ic_lock_idle_lock)
                .setOngoing(true)
                .build()
        }
    }
}
