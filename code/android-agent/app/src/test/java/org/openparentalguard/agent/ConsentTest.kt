package org.openparentalguard.agent

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.openparentalguard.agent.sync.Capabilities
import org.openparentalguard.agent.sync.Consent
import org.openparentalguard.agent.sync.LocationFix
import org.openparentalguard.agent.sync.SyncProtocol

class ConsentTest {
    private val off = Capabilities()
    private val allOn = Capabilities(location = true, comms = true, keywords = true)
    private val fix = LocationFix(-6.2, 106.8, 10.0, 5)

    @Test
    fun capabilities_are_off_unless_the_dashboard_says_on() {
        assertEquals(off, SyncProtocol.parseCapabilities("""{"blocked_packages":[]}"""))
        assertEquals(off, SyncProtocol.parseCapabilities("""{"capabilities":{}}"""))
        assertEquals(
            Capabilities(location = true, comms = false, keywords = true),
            SyncProtocol.parseCapabilities("""{"capabilities":{"location":true,"comms":false,"keywords":true}}"""),
        )
    }

    @Test
    fun keywords_are_watched_only_while_keyword_alerts_are_on() {
        val words = setOf("judi")
        assertEquals(emptySet<String>(), Consent.keywords(words, off))
        assertEquals(words, Consent.keywords(words, Capabilities(keywords = true)))
    }

    @Test
    fun location_is_sent_only_while_location_is_on() {
        assertNull(Consent.location(fix, off))
        assertNull(Consent.location(fix, Capabilities(comms = true, keywords = true)))
        assertEquals(fix, Consent.location(fix, Capabilities(location = true)))
    }

    @Test
    fun comms_are_read_only_while_on_and_only_every_tenth_push() {
        assertFalse(Consent.commsDue(0, off))
        assertTrue(Consent.commsDue(0, Capabilities(comms = true)))
        assertFalse(Consent.commsDue(3, Capabilities(comms = true)))
        assertTrue(Consent.commsDue(10, Capabilities(comms = true)))
    }

    @Test
    fun the_notice_lists_exactly_what_the_parent_can_see() {
        assertEquals("Your parent can see: app use and screen time", Consent.notice(off))
        assertEquals(
            "Your parent can see: app use and screen time, location, call & SMS log and contacts, keyword alerts",
            Consent.notice(allOn),
        )
        assertEquals(
            "Your parent can see: app use and screen time, keyword alerts",
            Consent.notice(Capabilities(keywords = true)),
        )
    }
}
