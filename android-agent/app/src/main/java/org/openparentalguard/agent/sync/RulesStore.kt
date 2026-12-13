package org.openparentalguard.agent.sync

/**
 * Holder shared between SyncClient (writer) and the enforcing services
 * (readers). Refreshed from the dashboard every poll cycle; SyncClient also
 * keeps the last rules it pulled, so they apply from start-up even while the
 * dashboard is out of reach.
 */
object RulesStore {
    @Volatile var blockedPackages: Set<String> = emptySet()

    /** Package -> allowed minutes of foreground use per day. Enforced against
     *  today's UsageStats; exceeding the budget blocks the app like a block-list hit. */
    @Volatile var timeLimits: Map<String, Int> = emptyMap()

    /** Domains (and their subdomains) to block in supported browsers. */
    @Volatile var blockedDomains: Set<String> = emptySet()

    /** Words and phrases to alert the parent about when typed, on screen, or in an SMS. */
    @Volatile var keywords: Set<String> = emptySet()

    /** Incoming calls to reject (CallGuardService). */
    @Volatile var callRules: CallRules = CallRules()

    /** sec2: what the parent turned on; gates location, comms and keyword collection. */
    @Volatile var capabilities: Capabilities = Capabilities()

    /** False until rules are known (pulled, or loaded from the last pull): until then empty sets mean "unknown". */
    @Volatile var rulesLoaded: Boolean = false

    @Volatile var lastForegroundPackage: String? = null
}
