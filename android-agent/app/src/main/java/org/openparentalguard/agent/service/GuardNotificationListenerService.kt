package org.openparentalguard.agent.service

import android.app.Notification
import android.service.notification.NotificationListenerService
import android.service.notification.StatusBarNotification
import org.openparentalguard.agent.sync.NotificationMetaStore
import org.openparentalguard.agent.sync.RulesStore

/**
 * Counts notifications per app while the parent has notifications on.
 * Reads only the package name and whether the notification is silent:
 * never the title, text, or extras.
 */
class GuardNotificationListenerService : NotificationListenerService() {
    override fun onNotificationPosted(sbn: StatusBarNotification) {
        if (!RulesStore.capabilities.notifications) return
        val pkg = sbn.packageName
        if (pkg == packageName) return
        NotificationMetaStore.record(this, pkg, isSilent(sbn.notification))
    }

    private fun isSilent(n: Notification): Boolean =
        n.sound == null && n.vibrate == null && (n.defaults and Notification.DEFAULT_SOUND) == 0
}
