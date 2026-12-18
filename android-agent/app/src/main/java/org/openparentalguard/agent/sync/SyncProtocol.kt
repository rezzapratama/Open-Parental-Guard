package org.openparentalguard.agent.sync

import org.json.JSONArray
import org.json.JSONException
import org.json.JSONObject
import uniffi.opg_core.EnforcementFailure
import uniffi.opg_core.NotificationMeta
import uniffi.opg_core.WebVisit
import uniffi.opg_core.Zone

/**
 * Wire format for /status (push) and /rules (pull). Pure — no Android framework
 * dependencies — so it is covered by JVM unit tests (ProtocolTest). Replaces the
 * earlier hand-rolled string building + regex parsing.
 */
/** A device location fix as reported in /status. Pure, so it lives with the wire format. */
data class LocationFix(
    val lat: Double,
    val lon: Double,
    val accuracyM: Double,
    val timeSec: Long,
    val trusted: Boolean = true,
)

/** One zone transition evaluated on the phone, queued until the dashboard takes it. */
data class GeofenceEvent(val zone: String, val entered: Boolean, val timeMs: Long)

/** One queued SOS, as /status sends it. Coordinates only when a fix exists. */
data class SosEvent(val id: String, val timeMs: Long, val lat: Double?, val lon: Double?)

/** One call-log row: who, when, how long. Never audio. */
data class CallEntry(val number: String, val name: String, val kind: String, val timeMs: Long, val durationSec: Long)

/** One SMS row. Deliberately has no field for the message text. */
data class SmsEntry(val id: String, val address: String, val kind: String, val timeMs: Long, val blocked: Boolean = false)

/** Satu permintaan orang tua untuk menampilkan isi satu pesan. */
data class PendingContentRequest(val id: String, val kind: String, val recordId: String, val expiresAtMs: Long)

/** Satu isi pesan yang dikirim balik sekali. Isi tidak pernah disimpan. */
data class ContentResult(val id: String, val ok: Boolean, val text: String, val truncated: Boolean)

/** Satu upaya blokir panggilan/SMS. Hanya metadata, tanpa isi pesan. */
data class BlockedAttempt(val kind: String, val number: String, val timeMs: Long, val action: String)

/** Permintaan sesi kamera, mikrofon, atau layar. */
data class RemoteRequest(val id: String, val kind: String, val expiresAtMs: Long)

/** Satu potongan media. `data` kosong saat ok=false. */
data class RemoteFrame(
    val id: String,
    val kind: String,
    val mime: String,
    val data: String,
    val bytes: Long,
    val ok: Boolean,
)

data class Contact(val name: String, val number: String)

data class CommsSnapshot(val calls: List<CallEntry>, val sms: List<SmsEntry>, val contacts: List<Contact>)

/**
 * A watched word the phone found: which word, how (one of the KIND_ values), in
 * which app or SMS conversation, and when. Deliberately has no field for the text
 * around it.
 */
data class KeywordAlert(val keyword: String, val kind: String, val app: String, val address: String, val timeMs: Long) {
    companion object {
        const val KIND_TYPED = "typed"
        const val KIND_SEEN = "seen"
        const val KIND_SMS_RECEIVED = "sms-received"
        const val KIND_SMS_SENT = "sms-sent"
    }
}

/** Incoming-call rules: numbers to reject, and whether only the allowed ones may call. */
data class CallRules(
    val blocked: Set<String> = emptySet(),
    val allowed: Set<String> = emptySet(),
    val allowedOnly: Boolean = false,
)

/** sec2: monitoring the parent turned on in the dashboard. Off unless the dashboard says on. */
data class Capabilities(
    val location: Boolean = false,
    val comms: Boolean = false,
    val keywords: Boolean = false,
    val web: Boolean = false,
    val webHistory: Boolean = false,
    val notifications: Boolean = false,
    val dataUsage: Boolean = false,
)

object SyncProtocol {
    fun statusBody(
        token: String,
        foregroundPackage: String,
        timestampSec: Long,
        usageTodayMs: Long,
        weeklyUsage: Map<String, Long>,
        location: LocationFix? = null,
        locationStatus: String? = null,
        geofenceEvents: List<GeofenceEvent>? = null,
        sos: List<SosEvent>? = null,
        comms: CommsSnapshot? = null,
        keywordAlerts: List<KeywordAlert> = emptyList(),
        enforcementTier: String = DeviceOwnerTier.ACCESSIBILITY,
        accessibilityOn: Boolean = true,
        pausedPackages: Set<String> = emptySet(),
        enforcementFailures: List<EnforcementFailure> = emptyList(),
        webStatus: String? = null,
        domainVisits: List<WebVisit>? = null,
        notificationMeta: List<NotificationMeta>? = null,
        exceptionRequests: List<ExceptionRequests.Request> = emptyList(),
        dataUsage: List<AppDataUsage> = emptyList(),
        blockedCategories: Map<String, Int> = emptyMap(),
        contentResult: ContentResult? = null,
        blockedAttempts: List<BlockedAttempt> = emptyList(),
        remoteFrame: RemoteFrame? = null,
    ): String {
        val weekly = JSONObject()
        for ((pkg, ms) in weeklyUsage) weekly.put(pkg, ms)
        val body = JSONObject()
            .put("token", token)
            .put("foreground_package", foregroundPackage)
            .put("timestamp", timestampSec)
            .put("usage_today_ms", usageTodayMs)
            .put("weekly_usage", weekly)
            .put("enforcement_tier", enforcementTier)
            // Off means blocking and limits stopped (or, as device owner, apps with a limit paused).
            .put("accessibility_on", accessibilityOn)
            .put("paused_packages", JSONArray(pausedPackages.sorted()))
            .put(
                "enforcement_failures",
                JSONArray(
                    enforcementFailures.sortedWith(compareBy({ it.code }, { it.`package` }))
                        .map { JSONObject().put("code", it.code).put("package", it.`package`) },
                ),
            )
        // Omitted (not null) when there is no fix yet, e.g. location not granted.
        if (location != null) {
            body.put(
                "location",
                JSONObject()
                    .put("lat", location.lat)
                    .put("lon", location.lon)
                    .put("accuracy_m", location.accuracyM)
                    .put("time", location.timeSec)
                    .put("trusted", location.trusted),
            )
        }
        // Only while the parent has location on; tells "denied" from "GPS off".
        if (locationStatus != null) body.put("location_status", locationStatus)
        // Present on every M5 push while location is on, even when empty: its
        // presence tells the dashboard the phone evaluates zones itself.
        if (geofenceEvents != null) {
            body.put(
                "geofence_events",
                JSONArray().apply {
                    geofenceEvents.forEach {
                        put(JSONObject().put("zone", it.zone).put("entered", it.entered).put("time", it.timeMs))
                    }
                },
            )
        }
        if (sos != null) {
            body.put(
                "sos",
                JSONArray().apply {
                    sos.forEach {
                        put(
                            JSONObject().put("id", it.id).put("time", it.timeMs)
                                .put("lat", it.lat ?: JSONObject.NULL)
                                .put("lon", it.lon ?: JSONObject.NULL),
                        )
                    }
                },
            )
        }
        if (webStatus != null) body.put("web_status", webStatus)
        if (domainVisits != null) {
            body.put(
                "domain_visits",
                JSONArray().apply {
                    domainVisits.forEach {
                        put(
                            JSONObject().put("domain", it.domain)
                                .put("count", it.count.toLong())
                                .put("time", it.timeMs.toLong()),
                        )
                    }
                },
            )
        }
        // Only on the pushes that carry it (see SyncClient); absent = nothing new.
        if (notificationMeta != null) {
            body.put(
                "notification_meta",
                JSONArray().apply {
                    notificationMeta.forEach {
                        put(
                            JSONObject().put("package", it.`package`)
                                .put("count", it.count.toLong())
                                .put("muted", it.muted)
                                .put("time_ms", it.timeMs.toLong()),
                        )
                    }
                },
            )
        }
        if (comms != null) body.put("comms", commsJson(comms))
        if (keywordAlerts.isNotEmpty()) body.put("keyword_alerts", keywordAlertsJson(keywordAlerts))
        if (exceptionRequests.isNotEmpty()) body.put("exception_requests", ExceptionRequests.queueJson(exceptionRequests))
        if (dataUsage.isNotEmpty()) {
            body.put("data_usage", JSONArray(dataUsage.map {
                JSONObject().put("package", it.packageName)
                    .put("mobile_bytes", it.mobileBytes)
                    .put("wifi_bytes", it.wifiBytes)
                    .put("time_ms", it.timeMs)
            }))
        }
        if (blockedCategories.isNotEmpty()) body.put("blocked_categories", JSONObject(blockedCategories))
        if (contentResult != null) {
            body.put(
                "content_result",
                JSONObject().put("id", contentResult.id).put("ok", contentResult.ok)
                    .put("text", contentResult.text).put("truncated", contentResult.truncated),
            )
        }
        if (blockedAttempts.isNotEmpty()) body.put("blocked_attempts", blockedAttemptsJson(blockedAttempts))
        if (remoteFrame != null) {
            body.put(
                "remote_frame",
                JSONObject().put("id", remoteFrame.id).put("kind", remoteFrame.kind)
                    .put("mime", remoteFrame.mime).put("data", remoteFrame.data)
                    .put("bytes", remoteFrame.bytes).put("ok", remoteFrame.ok),
            )
        }
        return body.toString()
    }

    /** Also the on-phone storage format of the queue of alerts not yet delivered. */
    fun keywordAlertsJson(alerts: List<KeywordAlert>): JSONArray = JSONArray(
        alerts.map {
            JSONObject().put("keyword", it.keyword).put("kind", it.kind).put("app", it.app)
                .put("address", it.address).put("time_ms", it.timeMs)
        },
    )

    /** @throws org.json.JSONException on malformed JSON. */
    fun parseKeywordAlerts(json: String): List<KeywordAlert> {
        val arr = JSONArray(json)
        return (0 until arr.length()).map {
            val o = arr.getJSONObject(it)
            KeywordAlert(o.getString("keyword"), o.getString("kind"), o.optString("app"), o.optString("address"), o.getLong("time_ms"))
        }
    }

    private fun commsJson(c: CommsSnapshot): JSONObject = JSONObject()
        .put(
            "calls",
            JSONArray(
                c.calls.map {
                    JSONObject().put("number", it.number).put("name", it.name).put("kind", it.kind)
                        .put("time_ms", it.timeMs).put("duration_s", it.durationSec)
                },
            ),
        )
        .put(
            "sms",
            JSONArray(c.sms.map { JSONObject().put("id", it.id).put("address", it.address).put("kind", it.kind).put("time_ms", it.timeMs).put("blocked", it.blocked) }),
        )
        .put("contacts", JSONArray(c.contacts.map { JSONObject().put("name", it.name).put("number", it.number) }))

    /**
     * @throws org.json.JSONException on malformed JSON, so the caller's sync loop
     * keeps the last-known block list instead of wiping it (which would unblock
     * every app on one bad response).
     */
    fun parseBlockedPackages(json: String): Set<String> {
        val arr = JSONObject(json).optJSONArray("blocked_packages") ?: return emptySet()
        return (0 until arr.length()).map { arr.getString(it) }.toSet()
    }

    /** Package -> daily minute budget from the /rules payload; absent key -> no limits. */
    fun parseTimeLimits(json: String): Map<String, Int> {
        val obj = JSONObject(json).optJSONObject("time_limits") ?: return emptyMap()
        return obj.keys().asSequence().associateWith { obj.getInt(it) }
    }

    /** Domains to block in-browser; absent key -> none. Mirrors parseBlockedPackages. */
    fun parseBlockedDomains(json: String): Set<String> {
        val arr = JSONObject(json).optJSONArray("blocked_domains") ?: return emptySet()
        return (0 until arr.length()).map { arr.getString(it) }.toSet()
    }

    /** Zones to evaluate on the phone; absent key -> none. Invalid entries are dropped by opg-core. */
    fun parseZones(json: String): List<Zone> {
        val arr = JSONObject(json).optJSONArray("zones") ?: return emptyList()
        val out = ArrayList<Zone>(arr.length())
        for (i in 0 until arr.length()) {
            val obj = arr.optJSONObject(i) ?: continue
            val name = obj.optString("name").trim()
            if (name.isEmpty()) continue
            out.add(
                Zone(
                    name,
                    obj.optDouble("lat", Double.NaN),
                    obj.optDouble("lon", Double.NaN),
                    obj.optDouble("radius_m", 0.0),
                ),
            )
        }
        return out
    }

    /** SMS fallback number for SOS; empty when the parent set none. */
    fun parseEmergencyContact(json: String): String =
        JSONObject(json).optString("emergency_contact").trim()

    /**
     * True when a 410 from /rules carries the release code this phone got at pairing: the
     * parent unpaired it. The code never leaves the phone, so no other server can know it.
     */
    fun isRelease(goneBody: String, storedCode: String?): Boolean {
        if (storedCode.isNullOrEmpty()) return false
        val sent = try {
            JSONObject(goneBody).optString("release_code")
        } catch (e: JSONException) {
            return false
        }
        return sent == storedCode
    }

    /** Absent key -> no call rules: every call rings. */
    /** The pending reveal request in the rules payload, or null when there is none. */
    fun parseContentRequest(json: String): PendingContentRequest? {
        val obj = JSONObject(json).optJSONObject("content_request") ?: return null
        val id = obj.optString("id")
        val kind = obj.optString("kind")
        val recordId = obj.optString("record_id")
        val expires = obj.optLong("expires_at_ms")
        if (!CONTENT_ID.matches(id) || !CONTENT_ID.matches(recordId)) return null
        if (kind != "sms" && kind != "notification") return null
        if (expires <= 0) return null
        return PendingContentRequest(id, kind, recordId, expires)
    }

    /** Maximum characters of a revealed body kept in one result. */
    const val MAX_CONTENT_CHARS = 4096
    private val CONTENT_ID = Regex("^[A-Za-z0-9._:-]{1,64}$")

    /** Wraps a body, cutting it to the shared limit. */
    fun contentResult(id: String, text: String): ContentResult =
        ContentResult(id, true, text.take(MAX_CONTENT_CHARS), text.length > MAX_CONTENT_CHARS)

    /** Refusal without any body. */
    fun refusedContentResult(id: String): ContentResult = ContentResult(id, false, "", false)

    /**
     * Decides one reveal. Returns null without a request. The body comes from
     * [textFor] only when consent is active and the request has not expired.
     */
    fun revealResult(
        request: PendingContentRequest?,
        consent: Boolean,
        nowMs: Long,
        textFor: (PendingContentRequest) -> String?,
    ): ContentResult? {
        request ?: return null
        if (!consent || request.expiresAtMs <= nowMs) return refusedContentResult(request.id)
        val text = textFor(request) ?: return refusedContentResult(request.id)
        return contentResult(request.id, text)
    }

    /** The pending remote session request in the rules payload, or null. */
    fun parseRemoteRequest(json: String): RemoteRequest? {
        val obj = JSONObject(json).optJSONObject("remote_request") ?: return null
        val id = obj.optString("id")
        val kind = obj.optString("kind")
        val expires = obj.optLong("expires_at_ms")
        if (!CONTENT_ID.matches(id)) return null
        if (kind !in setOf("camera_front", "camera_back", "microphone", "screen")) return null
        if (expires <= 0) return null
        return RemoteRequest(id, kind, expires)
    }

    /** Metadata only: no message body ever enters this JSON. */
    fun blockedAttemptsJson(attempts: List<BlockedAttempt>): JSONArray = JSONArray(
        attempts.map {
            JSONObject().put("kind", it.kind).put("number", it.number)
                .put("time_ms", it.timeMs).put("action", it.action)
        },
    )

    fun parseCallRules(json: String): CallRules {        val obj = JSONObject(json).optJSONObject("call_rules") ?: return CallRules()
        fun strings(key: String): Set<String> {
            val arr = obj.optJSONArray(key) ?: return emptySet()
            return (0 until arr.length()).map { arr.getString(it) }.toSet()
        }
        return CallRules(strings("blocked"), strings("allowed"), obj.optBoolean("allowed_only"))
    }

    /** Absent key or field -> off: nothing is collected unless the parent turned it on. */
    fun parseCapabilities(json: String): Capabilities {
        val obj = JSONObject(json).optJSONObject("capabilities") ?: return Capabilities()
        return Capabilities(
            obj.optBoolean("location"), obj.optBoolean("comms"), obj.optBoolean("keywords"), obj.optBoolean("web"), obj.optBoolean("web_history"), obj.optBoolean("notifications"),
            dataUsage = obj.optBoolean("data_usage"),
        )
    }

    /** Words and phrases to alert on; absent key -> none. */
    fun parseKeywords(json: String): Set<String> {
        val arr = JSONObject(json).optJSONArray("keywords") ?: return emptySet()
        return (0 until arr.length()).map { arr.getString(it) }.toSet()
    }
}
