package org.openparentalguard.agent.service

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import androidx.core.content.ContextCompat
import org.openparentalguard.agent.sync.SyncClient

/**
 * Starts syncing after a reboot or an update of the agent, both of which stop it. The
 * Accessibility service starts it too, but only when it is on: without this, a phone with it
 * off would never sync again, so a raised limit or the parent's Unpair (which ends Device
 * Owner mode) would never reach it.
 */
class BootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val restart = intent.action == Intent.ACTION_BOOT_COMPLETED || intent.action == Intent.ACTION_MY_PACKAGE_REPLACED
        if (!restart || !SyncClient.isPaired(context)) return
        ContextCompat.startForegroundService(context, Intent(context, SyncForegroundService::class.java))
    }
}
