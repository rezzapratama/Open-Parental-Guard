package org.openparentalguard.agent.sync

// Enough to tell subscribers apart while ignoring a country code or trunk 0:
// "+62 812-3456-7890" and "0812 3456 7890" agree on their last 9 digits.
private const val SIGNIFICANT_DIGITS = 9

// Below this, only an exact match counts, so a short code can't match the tail of a longer number.
private const val MIN_SUFFIX_DIGITS = 6

/** Which incoming calls the parent's call rules reject. Pure, so it is JVM-tested (CallPolicyTest). */
object CallPolicy {
    fun sameNumber(a: String, b: String): Boolean {
        val da = a.filter(Char::isDigit)
        val db = b.filter(Char::isDigit)
        if (da.isEmpty() || db.isEmpty()) return false
        val n = minOf(SIGNIFICANT_DIGITS, da.length, db.length)
        return if (n < MIN_SUFFIX_DIGITS) da == db else da.takeLast(n) == db.takeLast(n)
    }

    /**
     * A blocked number is always rejected, even when also allowed. In allowed-only
     * mode every other number is rejected, and so is a caller whose number is hidden.
     */
    fun shouldReject(number: String?, rules: CallRules): Boolean {
        if (number == null || number.none(Char::isDigit)) return rules.allowedOnly
        if (rules.blocked.any { sameNumber(it, number) }) return true
        return rules.allowedOnly && rules.allowed.none { sameNumber(it, number) }
    }
}
