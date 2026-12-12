package org.openparentalguard.agent.sync

/** The block / time-limit decision, pure (JVM-tested in EnforcementTest). */
object Enforcement {
    /** True when [pkg] must leave the screen. [usedMs] (a usage query) runs only for an app with a limit. */
    fun shouldSendHome(pkg: String, blocked: Set<String>, limits: Map<String, Int>, usedMs: (String) -> Long): Boolean {
        if (pkg in blocked) return true
        val limitMinutes = limits[pkg] ?: return false
        return usedMs(pkg) >= limitMinutes * 60_000L
    }

    /**
     * The apps the Device Owner tier keeps suspended: the blocked ones, those past their daily
     * limit, and every app with a limit while the agent can't count (its Accessibility service
     * is off), since nothing would stop them at the limit. [usedMs] runs only while it counts.
     */
    fun toSuspend(blocked: Set<String>, limits: Map<String, Int>, canCount: Boolean, usedMs: (String) -> Long): Set<String> =
        blocked + limits.keys.filter { !canCount || shouldSendHome(it, emptySet(), limits, usedMs) }
}
