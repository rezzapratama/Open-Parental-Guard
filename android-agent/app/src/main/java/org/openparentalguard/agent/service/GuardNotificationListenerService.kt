package org.openparentalguard.agent.service

import android.app.Notification
import android.service.notification.NotificationListenerService
import android.service.notification.StatusBarNotification
import org.openparentalguard.agent.sync.NotificationContentStore
import org.openparentalguard.agent.sync.NotificationMetaStore
import org.openparentalguard.agent.sync.RulesStore

/**
 * Counts notifications per app while the parent has notifications on.
 * Reads only the package name and whether the notification is silent:
 * never the title, text, or extras.
 */
class GuardNotificationListenerService : NotificationListenerService() {
    override fun onNotificationPosted(sbn: StatusBarNotification) {
        val pkg = sbn.packageName
        if (pkg == packageName) return
        val now = System.currentTimeMillis()
        if (RulesStore.capabilities.notifications) {
            NotificationMetaStore.record(this, pkg, isSilent(sbn.notification), now)
        }
        if (RulesStore.messageContentConsent) {
            val extras = sbn.notification.extras
            NotificationContentStore.capture(
                this,
                pkg,
                extras.getCharSequence(Notification.EXTRA_TITLE)?.toString().orEmpty(),
                extras.getCharSequence(Notification.EXTRA_TEXT)?.toString().orEmpty(),
                now,
            )
        }
    }

    private fun isSilent(n: Notification): Boolean =
        n.sound == null && n.vibrate == null && (n.defaults and Notification.DEFAULT_SOUND) == 0
}
