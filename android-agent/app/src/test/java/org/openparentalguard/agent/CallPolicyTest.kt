package org.openparentalguard.agent

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.openparentalguard.agent.sync.CallPolicy
import org.openparentalguard.agent.sync.CallRules

class CallPolicyTest {
    @Test
    fun localAndInternationalFormsAreTheSameNumber() {
        assertTrue(CallPolicy.sameNumber("+62 812-3456-7890", "081234567890"))
        assertTrue(CallPolicy.sameNumber("(650) 555-1234", "+16505551234"))
        assertFalse(CallPolicy.sameNumber("081234567890", "081234567891"))
    }

    @Test
    fun shortCodesMatchOnlyExactly() {
        assertTrue(CallPolicy.sameNumber("1500", "1500"))
        assertFalse(CallPolicy.sameNumber("1500", "0811500"))
        assertFalse(CallPolicy.sameNumber("112", "08112"))
    }

    @Test
    fun textWithoutDigitsIsNeverANumber() {
        assertFalse(CallPolicy.sameNumber("Mom", "---"))
        assertFalse(CallPolicy.sameNumber("", ""))
    }

    @Test
    fun noRulesLetEveryCallRing() {
        val none = CallRules()
        assertFalse(CallPolicy.shouldReject("+16505551234", none))
        assertFalse(CallPolicy.shouldReject(null, none))
        assertFalse(CallPolicy.shouldReject("", none))
    }

    @Test
    fun blockedNumbersAreRejectedInAnyFormat() {
        val rules = CallRules(blocked = setOf("0812-3456-7890"))
        assertTrue(CallPolicy.shouldReject("+6281234567890", rules))
        assertFalse(CallPolicy.shouldReject("+6281234567899", rules))
    }

    @Test
    fun allowedOnlyLetsOnlyListedNumbersAndHidesNothing() {
        val rules = CallRules(allowed = setOf("+1 650 555 1234"), allowedOnly = true)
        assertFalse(CallPolicy.shouldReject("6505551234", rules))
        assertTrue(CallPolicy.shouldReject("6505559999", rules))
        assertTrue(CallPolicy.shouldReject(null, rules)) // hidden caller
        assertTrue(CallPolicy.shouldReject("", rules))
    }

    @Test
    fun allowedListIsIgnoredUntilAllowedOnlyIsOn() {
        val rules = CallRules(allowed = setOf("6505551234"))
        assertFalse(CallPolicy.shouldReject("6505559999", rules))
    }

    @Test
    fun blockWinsOverAllow() {
        val rules = CallRules(blocked = setOf("6505551234"), allowed = setOf("6505551234"), allowedOnly = true)
        assertTrue(CallPolicy.shouldReject("6505551234", rules))
    }
}
