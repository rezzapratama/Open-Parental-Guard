package org.openparentalguard.agent.sync

import uniffi.opg_core.EnforcementFailure

/**
 * What the agent could not enforce right now, keyed by (code, package) so the
 * latest report per pair wins. SyncClient sends a snapshot with every status
 * push; the dashboard replaces its list with that snapshot.
 */
object EnforcementFailures {
    private val entries = LinkedHashMap<Pair<String, String>, EnforcementFailure>()

    @Synchronized
    fun report(code: String, packageName: String = "") {
        entries[code to packageName] = EnforcementFailure(code, packageName)
    }

    @Synchronized
    fun resolve(code: String, packageName: String = "") {
        entries.remove(code to packageName)
    }

    /** Drops this code's entries that are no longer failing. */
    @Synchronized
    fun retain(code: String, packageNames: Set<String>) {
        entries.keys.removeAll { (c, p) -> c == code && p !in packageNames }
    }

    @Synchronized
    fun snapshot(): List<EnforcementFailure> = entries.values.toList()

    @Synchronized
    fun clear() {
        entries.clear()
    }
}
