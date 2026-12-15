package org.openparentalguard.agent.sync

// Call/SMS/contacts ride on every 10th push (~5 min): the contact list is too big
// to resend every 30 s. The dashboard merges, so resending is harmless.
private const val COMMS_EVERY_N_PUSHES = 10

/**
 * sec2: the one place that decides what may leave the phone. Location, the call/SMS
 * log and keyword alerts are collected only while the parent has them turned on, and
 * the notice the child always sees lists exactly those.
 */
object Consent {
    fun keywords(rules: Set<String>, caps: Capabilities): Set<String> = if (caps.keywords) rules else emptySet()

    fun location(fix: LocationFix?, caps: Capabilities): LocationFix? = if (caps.location) fix else null

    fun commsDue(pushes: Int, caps: Capabilities): Boolean = caps.comms && pushes % COMMS_EVERY_N_PUSHES == 0

    /** The persistent notification's text: what the parent can see right now. */
    fun notice(caps: Capabilities): String {
        val seen = listOf("app use and screen time") + listOfNotNull(
            "location".takeIf { caps.location },
            "call & SMS log and contacts".takeIf { caps.comms },
            "keyword alerts".takeIf { caps.keywords },
            "web filter".takeIf { caps.web },
            "notification summary".takeIf { caps.notifications },
        )
        return "Your parent can see: " + seen.joinToString(", ")
    }
}
