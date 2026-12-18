package org.openparentalguard.agent

import org.json.JSONException
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.openparentalguard.agent.pairing.PairingProtocol
import org.openparentalguard.agent.sync.CallEntry
import org.openparentalguard.agent.sync.CommsReader
import org.openparentalguard.agent.sync.CallRules
import org.openparentalguard.agent.sync.CommsSnapshot
import org.openparentalguard.agent.sync.DeviceOwnerTier
import org.openparentalguard.agent.sync.GeofenceEvent
import org.openparentalguard.agent.sync.SosEvent
import org.openparentalguard.agent.sync.Contact
import org.openparentalguard.agent.sync.KeywordAlert
import org.openparentalguard.agent.sync.LocationFix
import org.openparentalguard.agent.sync.SmsEntry
import org.openparentalguard.agent.sync.PendingContentRequest
import org.openparentalguard.agent.sync.BlockedAttempt
import org.openparentalguard.agent.sync.SyncProtocol
import uniffi.opg_core.EnforcementFailure

/** Locks the dashboard sync wire format the agent produces and consumes. */
class ProtocolTest {

    @Test
    fun pairingSuccess() {
        val remote = PairingProtocol.parseResponse(
            """{"status":"paired","token":"t","remote_host":"100.64.0.5","remote_authkey":"tskey-auth-x"}""",
        )
        assertEquals("100.64.0.5", remote.remoteHost)
        assertEquals("tskey-auth-x", remote.remoteAuthKey)
        assertNull(PairingProtocol.parseResponse("""{"status":"paired","token":"t"}""").remoteHost)
        val r = PairingProtocol.parseResponse("""{"status":"paired","token":"abc123"}""")
        assertTrue(r.success)
        assertEquals("abc123", r.token)
        assertEquals("paired", r.message)
        assertNull(r.releaseCode) // an older dashboard sends none
    }

    @Test
    fun pairingKeepsTheReleaseCode() {
        val r = PairingProtocol.parseResponse("""{"status":"paired","token":"abc123","release_code":"f00d"}""")
        assertEquals("f00d", r.releaseCode)
    }

    @Test
    fun pairingInvalidCodeHasNoToken() {
        val r = PairingProtocol.parseResponse("""{"status":"invalid_code","token":null}""")
        assertFalse(r.success)
        assertNull(r.token)
        assertEquals("invalid_code", r.message)
    }

    @Test
    fun pairingMalformedResponseIsError() {
        val r = PairingProtocol.parseResponse("not json at all")
        assertFalse(r.success)
        assertNull(r.token)
        assertEquals("error", r.message)
    }

    @Test
    fun pairingRequestEscapesDeviceName() {
        val obj = JSONObject(PairingProtocol.requestBody("123456", """Pixel "7""""))
        assertEquals("123456", obj.getString("code"))
        assertEquals("""Pixel "7"""", obj.getString("device_name"))
    }

    @Test
    fun rulesParsesPackages() {
        assertEquals(
            setOf("com.a", "com.b"),
            SyncProtocol.parseBlockedPackages("""{"blocked_packages":["com.a","com.b"]}"""),
        )
    }

    @Test
    fun rulesEmptyListIsEmptySet() {
        assertEquals(emptySet<String>(), SyncProtocol.parseBlockedPackages("""{"blocked_packages":[]}"""))
    }

    @Test(expected = JSONException::class)
    fun rulesMalformedThrowsSoCallerKeepsLastRules() {
        SyncProtocol.parseBlockedPackages("garbage")
    }

    @Test
    fun timeLimitsParsed() {
        val limits = SyncProtocol.parseTimeLimits(
            """{"blocked_packages":[],"time_limits":{"com.instagram.android":30,"com.x":0}}""",
        )
        assertEquals(mapOf("com.instagram.android" to 30, "com.x" to 0), limits)
    }

    @Test
    fun timeLimitsAbsentIsEmptyMap() {
        assertEquals(emptyMap<String, Int>(), SyncProtocol.parseTimeLimits("""{"blocked_packages":[]}"""))
    }

    @Test
    fun statusBodyHasAllFields() {
        val obj = JSONObject(SyncProtocol.statusBody("tok", "com.x", 1700L, 42L, emptyMap()))
        assertEquals("tok", obj.getString("token"))
        assertEquals("com.x", obj.getString("foreground_package"))
        assertEquals(1700L, obj.getLong("timestamp"))
        assertEquals(42L, obj.getLong("usage_today_ms"))
        assertEquals(0, obj.getJSONObject("weekly_usage").length())
        // No fix yet: the key is left out, which the dashboard reads as "no location".
        assertFalse(obj.has("location"))
        assertFalse(obj.has("comms")) // not a comms push
        assertFalse(obj.has("keyword_alerts")) // nothing found
        assertEquals(DeviceOwnerTier.ACCESSIBILITY, obj.getString("enforcement_tier"))
        assertTrue(obj.getBoolean("accessibility_on"))
        assertEquals(0, obj.getJSONArray("paused_packages").length())
        assertEquals(0, obj.getJSONArray("enforcement_failures").length())
    }

    @Test
    fun statusBodyReportsEnforcementFailuresSorted() {
        val obj = JSONObject(
            SyncProtocol.statusBody(
                "tok", "com.x", 1L, 0L, emptyMap(),
                enforcementFailures = listOf(
                    EnforcementFailure("suspend_error", ""),
                    EnforcementFailure("home_failed", "com.b"),
                    EnforcementFailure("home_failed", "com.a"),
                ),
            ),
        )
        assertEquals(
            """[{"code":"home_failed","package":"com.a"},{"code":"home_failed","package":"com.b"},{"code":"suspend_error","package":""}]""",
            obj.getJSONArray("enforcement_failures").toString(),
        )
    }

    @Test
    fun statusBodyReportsAccessibilityOffAndPausedApps() {
        val obj = JSONObject(
            SyncProtocol.statusBody(
                "tok", "com.x", 1L, 0L, emptyMap(),
                accessibilityOn = false, pausedPackages = setOf("com.video", "com.game"),
            ),
        )
        assertFalse(obj.getBoolean("accessibility_on"))
        assertEquals("""["com.game","com.video"]""", obj.getJSONArray("paused_packages").toString())
    }

    @Test
    fun statusBodyReportsTheTier() {
        val obj = JSONObject(
            SyncProtocol.statusBody("tok", "com.x", 1L, 0L, emptyMap(), enforcementTier = DeviceOwnerTier.DEVICE_OWNER),
        )
        assertEquals("device_owner", obj.getString("enforcement_tier"))
    }

    @Test
    fun statusBodyCarriesTheLocationTrustAndStatus() {
        val fix = LocationFix(-6.2, 106.8, 12.0, 5L, trusted = false)
        val obj = JSONObject(
            SyncProtocol.statusBody("tok", "com.x", 1L, 0L, emptyMap(), location = fix, locationStatus = "no_permission"),
        )
        assertFalse(obj.getJSONObject("location").getBoolean("trusted"))
        assertEquals("no_permission", obj.getString("location_status"))
        // Older agents had no status: the key must not appear as a JSON null.
        val plain = JSONObject(SyncProtocol.statusBody("tok", "com.x", 1L, 0L, emptyMap()))
        assertFalse(plain.has("location_status"))
    }

    @Test
    fun parseZonesKeepsNamedEntriesAndDropsTheRest() {
        val json = """
            {"zones":[
              {"name":"Sekolah","lat":-6.2,"lon":106.8,"radius_m":300.0},
              {"name":"  ","lat":0.0,"lon":0.0,"radius_m":10.0},
              {"nama":"salah"}
            ]}
        """.trimIndent()
        val zones = SyncProtocol.parseZones(json)
        assertEquals(1, zones.size)
        assertEquals("Sekolah", zones[0].name)
        assertEquals(300.0, zones[0].radiusM, 0.001)
        assertTrue(SyncProtocol.parseZones("{}").isEmpty())
    }

    @Test
    fun statusBodyMarksTheM5AgentWithGeofenceEvents() {
        val events = listOf(GeofenceEvent("Sekolah", true, 123L))
        val with = JSONObject(SyncProtocol.statusBody("tok", "com.x", 1L, 0L, emptyMap(), geofenceEvents = events))
        val arr = with.getJSONArray("geofence_events")
        assertEquals(1, arr.length())
        assertTrue(arr.getJSONObject(0).getBoolean("entered"))
        // An empty list still marks the agent, so the dashboard trusts it.
        val empty = JSONObject(SyncProtocol.statusBody("tok", "com.x", 1L, 0L, emptyMap(), geofenceEvents = emptyList()))
        assertTrue(empty.has("geofence_events"))
        // Null keeps the dashboard-side evaluation for agents that cannot evaluate.
        assertFalse(JSONObject(SyncProtocol.statusBody("tok", "com.x", 1L, 0L, emptyMap())).has("geofence_events"))
    }

    @Test
    fun statusBodyCarriesSosWithOptionalCoordinates() {
        val sos = listOf(SosEvent("abc", 123L, -6.2, null))
        val obj = JSONObject(SyncProtocol.statusBody("tok", "com.x", 1L, 0L, emptyMap(), sos = sos))
        val entry = obj.getJSONArray("sos").getJSONObject(0)
        assertEquals("abc", entry.getString("id"))
        assertEquals(-6.2, entry.getDouble("lat"), 0.0001)
        assertTrue(entry.isNull("lon"))
        assertFalse(JSONObject(SyncProtocol.statusBody("tok", "com.x", 1L, 0L, emptyMap())).has("sos"))
    }

    @Test
    fun parseCapabilitiesReadsWebAndDefaultsOff() {
        val caps = SyncProtocol.parseCapabilities("""{"capabilities":{"location":true,"web":true}}""")
        assertTrue(caps.location)
        assertTrue(caps.web)
        assertFalse(caps.comms)
        assertFalse(SyncProtocol.parseCapabilities("{}").web)
    }

    @Test
    fun statusBodyCarriesTheWebStatus() {
        val obj = JSONObject(SyncProtocol.statusBody("tok", "com.x", 1L, 0L, emptyMap(), webStatus = "active"))
        assertEquals("active", obj.getString("web_status"))
        assertFalse(JSONObject(SyncProtocol.statusBody("tok", "com.x", 1L, 0L, emptyMap())).has("web_status"))
    }

    @Test
    fun parseCapabilitiesReadsWebHistory() {
        val caps = SyncProtocol.parseCapabilities("""{"capabilities":{"web":true,"web_history":true}}""")
        assertTrue(caps.web)
        assertTrue(caps.webHistory)
        assertFalse(SyncProtocol.parseCapabilities("{}").webHistory)
    }

    @Test
    fun statusBodyCarriesAggregatedDomainVisits() {
        val visits = listOf(uniffi.opg_core.WebVisit("contoh.com", 3u, 123uL))
        val obj = JSONObject(SyncProtocol.statusBody("tok", "com.x", 1L, 0L, emptyMap(), domainVisits = visits))
        val entry = obj.getJSONArray("domain_visits").getJSONObject(0)
        assertEquals("contoh.com", entry.getString("domain"))
        assertEquals(3, entry.getInt("count"))
        assertEquals(123L, entry.getLong("time"))
        assertFalse(JSONObject(SyncProtocol.statusBody("tok", "com.x", 1L, 0L, emptyMap())).has("domain_visits"))
    }

    @Test
    fun parseCapabilitiesReadsNotifications() {
        val caps = SyncProtocol.parseCapabilities("""{"capabilities":{"notifications":true}}""")
        assertTrue(caps.notifications)
        assertFalse(SyncProtocol.parseCapabilities("{}").notifications)
    }

    @Test
    fun statusBodyCarriesOnlyNotificationMetadata() {
        val meta = listOf(uniffi.opg_core.NotificationMeta("com.contoh", 3u, true, 123uL))
        val obj = JSONObject(SyncProtocol.statusBody("tok", "com.x", 1L, 0L, emptyMap(), notificationMeta = meta))
        val entry = obj.getJSONArray("notification_meta").getJSONObject(0)
        assertEquals(setOf("package", "count", "muted", "time_ms"), entry.keys().asSequence().toSet())
        assertEquals("com.contoh", entry.getString("package"))
        assertEquals(3, entry.getInt("count"))
        assertTrue(entry.getBoolean("muted"))
        assertFalse(JSONObject(SyncProtocol.statusBody("tok", "com.x", 1L, 0L, emptyMap())).has("notification_meta"))
    }

    @Test
    fun smsMetadataCarriesTheBlockedFlagButNoBody() {
        val comms = CommsSnapshot(emptyList(), listOf(SmsEntry("1", "+6281", "received", 5L, true)), emptyList())
        val entry = JSONObject(SyncProtocol.statusBody("tok", "com.x", 1L, 0L, emptyMap(), comms = comms))
            .getJSONObject("comms").getJSONArray("sms").getJSONObject(0)
        assertTrue(entry.getBoolean("blocked"))
        assertEquals(setOf("id", "address", "kind", "time_ms", "blocked"), entry.keys().asSequence().toSet())
    }

    @Test
    fun parseEmergencyContactDefaultsToEmpty() {
        assertEquals("+62812", SyncProtocol.parseEmergencyContact("""{"emergency_contact":"+62812"}"""))
        assertEquals("", SyncProtocol.parseEmergencyContact("{}"))
    }

    @Test
    fun onlyTheCodeFromPairingReleasesThePhone() {
        assertTrue(SyncProtocol.isRelease("""{"release_code":"f00d"}""", "f00d"))
        assertFalse(SyncProtocol.isRelease("""{"release_code":"beef"}""", "f00d"))
        assertFalse(SyncProtocol.isRelease("""{}""", "f00d"))
        assertFalse(SyncProtocol.isRelease("gone", "f00d"))
        // Paired without a code (older dashboard): nothing can release it, not even an empty code.
        assertFalse(SyncProtocol.isRelease("""{"release_code":""}""", null))
        assertFalse(SyncProtocol.isRelease("""{"release_code":""}""", ""))
    }

    @Test
    fun deviceOwnerProtectsOnlyWithAReleaseCode() {
        assertEquals(DeviceOwnerTier.ACCESSIBILITY, DeviceOwnerTier.tierOf(isDeviceOwner = false, hasReleaseCode = true))
        assertEquals(DeviceOwnerTier.DEVICE_OWNER, DeviceOwnerTier.tierOf(isDeviceOwner = true, hasReleaseCode = true))
        assertEquals(DeviceOwnerTier.DEVICE_OWNER_INACTIVE, DeviceOwnerTier.tierOf(isDeviceOwner = true, hasReleaseCode = false))
    }

    @Test
    fun statusBodyCarriesKeywordAlertsWithoutText() {
        val alert = KeywordAlert("judi", KeywordAlert.KIND_SMS_RECEIVED, "", "+6281", 1_700_000_000_000L)
        val arr = JSONObject(SyncProtocol.statusBody("tok", "com.x", 1L, 0L, emptyMap(), keywordAlerts = listOf(alert)))
            .getJSONArray("keyword_alerts")
        val o = arr.getJSONObject(0)
        // Exactly these keys, the ones the dashboard's KeywordAlert reads: nowhere to put text.
        assertEquals(setOf("keyword", "kind", "app", "address", "time_ms"), o.keys().asSequence().toSet())
        assertEquals("sms-received", o.getString("kind"))
        assertEquals(1_700_000_000_000L, o.getLong("time_ms"))
    }

    @Test
    fun keywordAlertQueueRoundTrips() {
        val alerts = listOf(
            KeywordAlert("judi", KeywordAlert.KIND_TYPED, "com.whatsapp", "", 5L),
            KeywordAlert("narkoba", KeywordAlert.KIND_SMS_SENT, "", "+6281", 6L),
        )
        assertEquals(alerts, SyncProtocol.parseKeywordAlerts(SyncProtocol.keywordAlertsJson(alerts).toString()))
    }

    @Test
    fun keywordsParsedFromRules() {
        assertEquals(setOf("judi online"), SyncProtocol.parseKeywords("""{"keywords":["judi online"]}"""))
        assertTrue(SyncProtocol.parseKeywords("""{"blocked_packages":[]}""").isEmpty())
    }

    @Test
    fun callRulesParsedFromRules() {
        val rules = SyncProtocol.parseCallRules(
            """{"call_rules":{"blocked":["+6281"],"allowed":["+6282","+6283"],"allowed_only":true}}""",
        )
        assertEquals(CallRules(setOf("+6281"), setOf("+6282", "+6283"), true), rules)
        assertEquals(CallRules(), SyncProtocol.parseCallRules("""{"blocked_packages":[]}"""))
    }

    @Test
    fun statusBodySerializesCommsMetadataOnly() {
        val comms = CommsSnapshot(
            calls = listOf(CallEntry("+6281", "Mom", "missed", 1_700_000_000_000L, 0L)),
            sms = listOf(SmsEntry("2", "+6282", "received", 1_700_000_100_000L)),
            contacts = listOf(Contact("Mom", "+6281")),
        )
        val obj = JSONObject(SyncProtocol.statusBody("tok", "com.x", 1700L, 42L, emptyMap(), comms = comms))
            .getJSONObject("comms")
        val call = obj.getJSONArray("calls").getJSONObject(0)
        assertEquals("+6281", call.getString("number"))
        assertEquals("Mom", call.getString("name"))
        assertEquals("missed", call.getString("kind"))
        assertEquals(1_700_000_000_000L, call.getLong("time_ms"))
        assertEquals(0L, call.getLong("duration_s"))
        // Exactly these keys: an SMS entry has nowhere to put message text.
        val sms = obj.getJSONArray("sms").getJSONObject(0)
        assertEquals(setOf("id", "address", "kind", "time_ms", "blocked"), sms.keys().asSequence().toSet())
        assertEquals("Mom", obj.getJSONArray("contacts").getJSONObject(0).getString("name"))
    }

    @Test
    fun smsQueryNeverAsksForMessageText() {
        assertEquals(setOf("_id", "address", "type", "date"), CommsReader.SMS_PROJECTION.toSet())
    }

    @Test
    fun providerTypeCodesMapToKinds() {
        // Codes as documented for CallLog.Calls.TYPE and Telephony.Sms.TYPE.
        assertEquals("incoming", CommsReader.callKind(1))
        assertEquals("outgoing", CommsReader.callKind(2))
        assertEquals("missed", CommsReader.callKind(3))
        assertEquals("other", CommsReader.callKind(99))
        assertEquals("received", CommsReader.smsKind(1))
        assertEquals("sent", CommsReader.smsKind(2))
        assertNull(CommsReader.smsKind(3)) // a draft was never exchanged
    }

    @Test
    fun statusBodySerializesLocation() {
        val fix = LocationFix(lat = -6.1754, lon = 106.8272, accuracyM = 12.5, timeSec = 1690L)
        val obj = JSONObject(SyncProtocol.statusBody("tok", "com.x", 1700L, 42L, emptyMap(), fix))
        val loc = obj.getJSONObject("location")
        assertEquals(-6.1754, loc.getDouble("lat"), 0.0)
        assertEquals(106.8272, loc.getDouble("lon"), 0.0)
        assertEquals(12.5, loc.getDouble("accuracy_m"), 0.0)
        assertEquals(1690L, loc.getLong("time"))
    }

    @Test
    fun statusBodySerializesWeeklyUsage() {
        val weekly = mapOf("com.a" to 60000L, "com.b" to 1000L)
        val obj = JSONObject(SyncProtocol.statusBody("tok", "com.x", 1700L, 42L, weekly))
        val usage = obj.getJSONObject("weekly_usage")
        assertEquals(60000L, usage.getLong("com.a"))
        assertEquals(1000L, usage.getLong("com.b"))
    }

    @Test
    fun blockedDomainsParsed() {
        assertEquals(
            setOf("example.com", "bad.net"),
            SyncProtocol.parseBlockedDomains("""{"blocked_domains":["example.com","bad.net"]}"""),
        )
    }

    @Test
    fun blockedDomainsAbsentIsEmptySet() {
        assertEquals(emptySet<String>(), SyncProtocol.parseBlockedDomains("""{"blocked_packages":[]}"""))
    }

    @Test
    fun extractHostFromUrlForms() {
        val engine = NativePolicy.engine("""{"blocked_domains":[]}""")
        assertEquals("example.com", engine.checkDomain("example.com").host)
        assertEquals("example.com", engine.checkDomain("https://www.example.com/path?q=1").host)
        assertEquals("sub.example.com", engine.checkDomain("http://sub.example.com:8080/x").host)
        assertEquals("", engine.checkDomain("   ").host)
    }

    @Test
    fun isBlockedMatchesHostAndSubdomainsOnly() {
        val engine = NativePolicy.engine("""{"blocked_domains":["example.com"]}""")
        assertTrue(engine.checkDomain("example.com").blocked)
        assertTrue(engine.checkDomain("m.example.com").blocked)
        assertFalse(engine.checkDomain("notexample.com").blocked)
        assertFalse(engine.checkDomain("example.com.evil.net").blocked)
        assertFalse(engine.checkDomain("").blocked)
    }

    @Test
    fun a_paired_phone_pairs_again_only_with_the_dashboard_it_pins() {
        assertEquals("pin", PairingProtocol.pinForPairing(token = "tok", certPin = "pin"))
    }

    @Test
    fun an_unpaired_phone_or_one_paired_before_tls_trusts_the_first_dashboard() {
        assertNull(PairingProtocol.pinForPairing(token = null, certPin = null))
        assertNull(PairingProtocol.pinForPairing(token = null, certPin = "stale")) // released: the old pin is moot
        assertNull(PairingProtocol.pinForPairing(token = "tok", certPin = null)) // pre-TLS: can no longer sync
    }

    @Test
    fun contentRequestIsParsedAndValidated() {
        val json = """{"content_request":{"id":"req_1","device":"dev_1","kind":"sms","record_id":"sms:42","requested_at_ms":1000,"expires_at_ms":301000}}"""
        val request = SyncProtocol.parseContentRequest(json)
        assertEquals("req_1", request?.id)
        assertEquals("sms:42", request?.recordId)
        assertNull(SyncProtocol.parseContentRequest("{}"))
        assertNull(SyncProtocol.parseContentRequest("""{"content_request":{"id":"a/b","kind":"sms","record_id":"sms:1","expires_at_ms":1}}"""))
        assertNull(SyncProtocol.parseContentRequest("""{"content_request":{"id":"req_1","kind":"other","record_id":"sms:1","expires_at_ms":1}}"""))
        assertNull(SyncProtocol.parseContentRequest("""{"content_request":{"id":"req_1","kind":"sms","record_id":"sms:1","expires_at_ms":0}}"""))
    }

    @Test
    fun remoteRequestIsParsedAndValidated() {
        val json = """{"remote_request":{"id":"rem_1","device":"dev_1","kind":"camera_front","requested_at_ms":1000,"expires_at_ms":301000}}"""
        assertEquals("camera_front", SyncProtocol.parseRemoteRequest(json)?.kind)
        assertNull(SyncProtocol.parseRemoteRequest("{}"))
        assertNull(SyncProtocol.parseRemoteRequest("""{"remote_request":{"id":"rem_1","kind":"camera_side","expires_at_ms":1}}"""))
        assertNull(SyncProtocol.parseRemoteRequest("""{"remote_request":{"id":"a/b","kind":"camera_front","expires_at_ms":1}}"""))
    }

    @Test
    fun blockedAttemptsCarryMetadataOnly() {
        val array = SyncProtocol.blockedAttemptsJson(listOf(BlockedAttempt("call", "+6281", 5L, "blocked")))
        val entry = array.getJSONObject(0)
        assertEquals(setOf("kind", "number", "time_ms", "action"), entry.keys().asSequence().toSet())
        assertEquals("+6281", entry.getString("number"))
    }

    @Test
    fun revealResultHonorsConsentExpiryAndMissingText() {
        val request = PendingContentRequest("req_1", "sms", "sms:42", expiresAtMs = 2_000)
        assertNull(SyncProtocol.revealResult(null, true, 1_000) { "x" })
        assertFalse(SyncProtocol.revealResult(request, false, 1_000) { "x" }!!.ok)
        assertFalse(SyncProtocol.revealResult(request, true, 2_000) { "x" }!!.ok)
        assertFalse(SyncProtocol.revealResult(request, true, 1_000) { null }!!.ok)
        val ok = SyncProtocol.revealResult(request, true, 1_000) { "isi" }!!
        assertTrue(ok.ok)
        assertEquals("isi", ok.text)
    }

    @Test
    fun contentResultIsCappedAndRefusalHasNoText() {
        val long = "x".repeat(SyncProtocol.MAX_CONTENT_CHARS + 1)
        val result = SyncProtocol.contentResult("req_1", long)
        assertTrue(result.truncated)
        assertEquals(SyncProtocol.MAX_CONTENT_CHARS, result.text.length)
        assertFalse(SyncProtocol.contentResult("req_1", "short").truncated)
        val refused = SyncProtocol.refusedContentResult("req_1")
        assertFalse(refused.ok)
        assertTrue(refused.text.isEmpty())
    }
}
