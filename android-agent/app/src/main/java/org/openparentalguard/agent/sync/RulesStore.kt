package org.openparentalguard.agent.sync

import uniffi.opg_core.FamilyRules
import uniffi.opg_core.PolicyEngine
import uniffi.opg_core.PolicyException

/**
 * Holder shared between SyncClient (writer) and the enforcing services
 * (readers). The Rust [PolicyEngine] is the single source of rules; every
 * getter reads its snapshot. Refreshed from the dashboard every poll cycle;
 * SyncClient also keeps the last rules it pulled, so they apply from start-up
 * even while the dashboard is out of reach.
 */
object RulesStore {
    @Volatile private var engine: PolicyEngine? = null

    /** The shared engine, or null before any rules were accepted. */
    val policy: PolicyEngine? get() = engine

    fun rules(): FamilyRules? = engine?.rules()

    /**
     * Replaces every rule atomically. Returns false on an invalid payload;
     * the last good rules stay. Callers write the cache only after true.
     */
    @Synchronized
    fun replace(json: String): Boolean {
        val target = engine ?: PolicyEngine().also { engine = it }
        return try {
            target.replaceRulesJson(json)
            true
        } catch (e: PolicyException) {
            false
        }
    }

    /** Empties the rules after the parent unpaired this phone. */
    @Synchronized
    fun clear() {
        engine?.clear()
    }

    val blockedPackages: Set<String> get() = rules()?.blockedPackages?.toSet() ?: emptySet()

    /** Package -> allowed minutes of foreground use per day. Enforced against
     *  today's UsageStats; exceeding the budget blocks the app like a block-list hit. */
    val timeLimits: Map<String, Int>
        get() = rules()?.timeLimits?.mapValues { (_, minutes) ->
            if (minutes > Int.MAX_VALUE.toUInt()) Int.MAX_VALUE else minutes.toInt()
        } ?: emptyMap()

    /** Domains (and their subdomains) to block in supported browsers. */
    val blockedDomains: Set<String> get() = rules()?.blockedDomains?.toSet() ?: emptySet()

    /** Words and phrases to alert the parent about when typed, on screen, or in an SMS. */
    val keywords: Set<String>
        get() = Consent.keywords(rules()?.keywords?.toSet() ?: emptySet(), capabilities)

    /** sec2: what the parent turned on; gates location, comms and keyword collection. */
    val capabilities: Capabilities
        get() = rules()?.capabilities?.let {
            Capabilities(location = it.location, comms = it.comms, keywords = it.keywords)
        } ?: Capabilities()

    /** False until rules are known (pulled, or loaded from the last pull): until then empty sets mean "unknown". */
    @Volatile var rulesLoaded: Boolean = false

    @Volatile var lastForegroundPackage: String? = null
}

/** Maps the device clock's day to the weekday the policy engine expects. */
internal fun weekdayOf(day: java.time.DayOfWeek): uniffi.opg_core.Weekday = when (day) {
    java.time.DayOfWeek.MONDAY -> uniffi.opg_core.Weekday.MON
    java.time.DayOfWeek.TUESDAY -> uniffi.opg_core.Weekday.TUE
    java.time.DayOfWeek.WEDNESDAY -> uniffi.opg_core.Weekday.WED
    java.time.DayOfWeek.THURSDAY -> uniffi.opg_core.Weekday.THU
    java.time.DayOfWeek.FRIDAY -> uniffi.opg_core.Weekday.FRI
    java.time.DayOfWeek.SATURDAY -> uniffi.opg_core.Weekday.SAT
    java.time.DayOfWeek.SUNDAY -> uniffi.opg_core.Weekday.SUN
}
