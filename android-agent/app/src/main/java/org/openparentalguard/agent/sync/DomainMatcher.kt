package org.openparentalguard.agent.sync

/**
 * Pure URL-bar matching for web filtering — no Android dependencies, so it is
 * unit-tested (ProtocolTest). The accessibility service reads a browser's
 * URL-bar text and asks this whether the host is on the blocked list.
 */
object DomainMatcher {
    /**
     * Best-effort host from a browser URL-bar string, which may be a full URL,
     * a bare domain (Chrome shows just the domain when collapsed), or a search
     * query. Returns "" when there is no host-like token.
     */
    fun extractHost(text: String): String {
        var s = text.trim().lowercase()
        if (s.isEmpty()) return ""
        s = s.substringAfter("://") // strip scheme if present (no-op otherwise)
        s = s.substringBefore('/').substringBefore('?').substringBefore('#')
        s = s.substringBefore(' ') // a search query -> its first token
        s = s.substringAfterLast('@') // strip userinfo
        s = s.substringBefore(':') // strip port
        return s.removePrefix("www.")
    }

    /** True when host equals a blocked domain or is a subdomain of one. */
    fun isBlocked(host: String, blocked: Set<String>): Boolean {
        if (host.isEmpty()) return false
        return blocked.any { raw ->
            val d = raw.trim().lowercase().removePrefix("www.")
            d.isNotEmpty() && (host == d || host.endsWith(".$d"))
        }
    }
}
