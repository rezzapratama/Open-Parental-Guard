package org.openparentalguard.agent.sync

/**
 * Why the web filter is or is not running, shared with SyncClient for /status.
 * The strings match the wire contract (`WebStatus` in opg-core).
 */
object WebFilterState {
    const val ACTIVE = "active"
    const val CONSENT_REVOKED = "consent_revoked"
    const val PAUSED_OTHER_VPN = "paused_other_vpn"
    const val OFF = "off"

    @Volatile
    var status: String = OFF
        private set

    /** Set by the VPN service and by SyncClient when it cannot start it. */
    fun set(value: String) {
        status = value
    }
}
