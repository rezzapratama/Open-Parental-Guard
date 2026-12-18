package org.openparentalguard.agent.service

import android.os.Build
import android.telecom.Call
import android.telecom.CallScreeningService
import android.util.Log
import org.openparentalguard.agent.sync.BlockedAttemptStore
import org.openparentalguard.agent.sync.RulesStore
import org.openparentalguard.agent.sync.SyncClient
import uniffi.opg_core.isEmergencyNumber

/**
 * Rejects incoming calls the parent's call rules don't allow. Android binds it
 * once this app holds the call-screening role (Android 10+), granted from
 * MainActivity. A rejected call still lands in the call log, as blocked.
 */
class CallGuardService : CallScreeningService() {
    override fun onScreenCall(details: Call.Details) {
        // Telecom may start this process just for the call: use the last rules it saw.
        SyncClient.loadCachedRules(this)
        val incoming = Build.VERSION.SDK_INT < Build.VERSION_CODES.Q ||
            details.callDirection == Call.Details.DIRECTION_INCOMING
        val number = details.handle?.schemeSpecificPart
        // Emergency numbers always pass, even when no rules are loaded.
        val emergency = number != null && isEmergencyNumber(number)
        // No rules loaded means reject: a missing cache must not let calls through.
        val decision = RulesStore.policy?.shouldRejectCall(number)
        val reject = incoming && !emergency && (decision?.reject ?: true)
        if (reject) {
            BlockedAttemptStore.record(this, "call", number ?: "unknown", "blocked")
            Log.d(TAG, "Rejecting a call the parent's rules don't allow")
        }
        respondToCall(
            details,
            CallResponse.Builder()
                .setDisallowCall(reject)
                .setRejectCall(reject)
                .setSkipNotification(reject)
                .setSkipCallLog(false)
                .build(),
        )
    }

    companion object {
        private const val TAG = "CallGuardService"
    }
}
