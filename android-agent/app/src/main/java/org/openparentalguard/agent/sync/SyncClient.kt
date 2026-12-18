package org.openparentalguard.agent.sync

import android.content.Context
import android.net.VpnService
import android.util.Base64
import android.util.Log
import java.io.OutputStreamWriter
import java.net.HttpURLConnection
import java.net.URL
import org.openparentalguard.agent.pairing.TlsPinning
import org.openparentalguard.agent.remote.AudioClip
import org.openparentalguard.agent.remote.CameraSnapshot
import org.openparentalguard.agent.remote.RemoteSessionNotice
import org.openparentalguard.agent.service.AppMonitorAccessibilityService
import org.openparentalguard.agent.service.SyncForegroundService
import org.openparentalguard.agent.service.WebFilterService

private const val PREFS_NAME = "pairing"
private const val KEY_RELEASE_CODE = "release_code"
// Parent-provisioned remote path. The host stays in prefs; the auth key lives
// wrapped in RemoteKeyStore and is discarded after the first join.
private const val KEY_REMOTE_HOST = "remote_host"
// Legacy plain value, migrated into RemoteKeyStore on the next tick.
private const val KEY_REMOTE_AUTH_KEY = "remote_authkey"
private const val TAG = "SyncClient"
private const val POLL_INTERVAL_MS = 30_000L
private const val MAX_REMOTE_BYTES = 512 * 1024

/** Hostname of the embedded node; the tailnet stores it on first join. */
private fun remoteHostname(): String {
    val model = android.os.Build.MODEL.lowercase().replace(Regex("[^a-z0-9]+"), "-").trim('-')
    return "pagari-" + model.ifEmpty { "android" }
}

/**
 * Periodically pushes this device's status and pulls the blocked-app list
 * from the desktop dashboard, over the same LAN pairing connection. Runs on
 * a plain background thread for the process's lifetime — not a foreground
 * service, so polling stops if Android kills the process while backgrounded.
 */
object SyncClient {
    @Volatile private var started = false
    private var pushes = 0 // only the sync thread touches it
    private val remote = RemoteSupervisor() // only the sync thread touches it

    fun isPaired(context: Context): Boolean =
        context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE).getString("token", null) != null

    fun start(context: Context) {
        loadCachedRules(context)
        if (started) return
        started = true
        val app = context.applicationContext
        // Every fix feeds the local zone evaluator; queued events ride the next push.
        LocationTracker.onFix = { fix -> GeofenceStore.evaluate(app, fix) }
        val prefs = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        // Retensi bukti obrolan: sekali per proses, di luar thread sync.
        Thread { ChatEvidenceStore.prune(app) }.start()
        Thread {
            while (true) {
                var policiesApplied = false
                // Before the push and whether or not the dashboard is reachable: a matched
                // SMS waits in the alert queue until a push gets through. Caught on its own,
                // so a provider failure can't stop the sync that carries every other rule.
                try {
                    KeywordAlerts.report(
                        context,
                        SmsKeywordScanner.scan(context, RulesStore.keywords, RulesStore.rulesLoaded),
                    )
                } catch (e: Exception) {
                    Log.w(TAG, "SMS keyword scan failed", e)
                }
                val token = prefs.getString("token", null)
                val host = prefs.getString("host", null)
                val port = prefs.getString("port", null)?.toIntOrNull()
                val hasReleaseCode = prefs.getString(KEY_RELEASE_CODE, null) != null
                val pin = prefs.getString("cert_pin", null)
                // Fail closed: only sync once a cert is pinned, never over an unpinned (accept-any) connection.
                val pinned = pin?.takeIf { TlsPinning.pinnedSyncAllowed(it) }
                val remoteHost = prefs.getString(KEY_REMOTE_HOST, null)
                prefs.getString(KEY_REMOTE_AUTH_KEY, null)?.let {
                    RemoteKeyStore.save(context, it)
                    prefs.edit().remove(KEY_REMOTE_AUTH_KEY).apply()
                }
                val remoteKey = RemoteKeyStore.load(context)
                // Stored node state works after onboarding discards the single-use key.
                val remoteEnabled = !remoteHost.isNullOrBlank() &&
                    (remoteKey != null || RemoteNode.hasState(context))
                if (token != null && pinned == null) {
                    Log.w(TAG, "Paired before sec1 (no pinned cert) — re-pair to enable encrypted sync")
                }
                var lanOk: Boolean? = null
                if (token != null && host != null && port != null && pinned != null) {
                    lanOk = try {
                        // Rules first: their answer is where an unpaired phone learns it was released.
                        if (pullRules(host, port, token, pinned, context)) {
                            // Before the push, so the status names what this tick's rules paused.
                            applyDeviceOwnerPolicies(context)
                            policiesApplied = true
                            pushStatus(host, port, token, pinned, context, DeviceOwnerTier.tier(context, hasReleaseCode))
                        }
                        true
                    } catch (e: Exception) {
                        // LAN hiccup or dashboard offline; the remote path may cover it.
                        // Logged, because a bug in building the push lands here too.
                        Log.w(TAG, "LAN sync failed; retrying next tick", e)
                        // Data could not get through: text the parent's number once per SOS.
                        SosSender.sendSmsFallback(context)
                        false
                    }
                }
                if (lanOk == true) remote.lanSucceeded() else if (lanOk == false) remote.lanFailed()

                // The node is a fallback, not the default: it starts after repeated LAN
                // failure or urgent work, and sleeps after idle. Starting joins the
                // tailnet and blocks for seconds; acceptable on the sync thread.
                val urgent =
                    SosSender.pending(context).isNotEmpty() || KeywordAlerts.pending(context).isNotEmpty() ||
                        ExceptionRequests.pending(context).isNotEmpty()
                val online = NetworkState.isOnline(context)
                when (remote.tick(remoteEnabled, urgent, online, RemoteNode.status() != "off")) {
                    RemoteSupervisor.Action.START -> {
                        val started = RemoteNode.start(context, remoteKey.orEmpty(), remoteHostname())
                        remote.onStartResult(started)
                        // The key is single use; stored state now authenticates the node.
                        if (started) RemoteKeyStore.discardKey(context)
                    }
                    RemoteSupervisor.Action.STOP -> RemoteNode.stop()
                    RemoteSupervisor.Action.NONE -> {}
                }
                // LAN was just tried, so retry over the tailnet in the same tick.
                if (lanOk == false && remote.isUp && remoteHost != null &&
                    token != null && port != null && pinned != null) {
                    try {
                        if (pullRules(remoteHost, port, token, pinned, context)) {
                            applyDeviceOwnerPolicies(context)
                            policiesApplied = true
                            pushStatus(remoteHost, port, token, pinned, context, DeviceOwnerTier.tier(context, hasReleaseCode))
                        }
                        remote.remoteTrafficOk()
                    } catch (e: Exception) {
                        Log.w(TAG, "Remote sync failed", e)
                    }
                }
                // Also with the dashboard unreachable: limits still run out and Accessibility can still go off.
                if (!policiesApplied) applyDeviceOwnerPolicies(context)
                Thread.sleep(POLL_INTERVAL_MS)
            }
        }.start()
    }

    /**
     * Starts the DNS filter when the parent turned web on and consent exists,
     * and keeps [WebFilterState] honest when it cannot run.
     */
    private fun applyWebFilter(context: Context, caps: Capabilities) {
        if (!caps.web) {
            WebFilterState.set(WebFilterState.OFF)
            WebFilterService.stop(context)
            return
        }
        if (VpnService.prepare(context) != null) {
            WebFilterState.set(WebFilterState.CONSENT_REVOKED)
            return
        }
        WebFilterService.start(context)
    }

    private fun pushStatus(host: String, port: Int, token: String, pin: String, context: Context, tier: String) {
        val accessibilityOn = AppMonitorAccessibilityService.isOn(context)
        if (accessibilityOn) EnforcementFailures.resolve("accessibility_off")
        else EnforcementFailures.report("accessibility_off")
        val conn = (URL("https://$host:$port/status").openConnection() as HttpURLConnection).apply {
            requestMethod = "POST"
            doOutput = true
            connectTimeout = 5000
            readTimeout = 5000
            setRequestProperty("Content-Type", "application/json")
        }
        TlsPinning.applyPinned(conn, pin)
        // Fail here while the dashboard is unreachable (the phone is away from home),
        // before reading usage stats and the call/SMS/contact providers for nothing.
        conn.connect()
        val fg = RulesStore.lastForegroundPackage ?: ""
        val usageMs = UsageStatsReader.todayTotalForegroundMs(context)
        val weekly = UsageStatsReader.last7DaysUsage(context)
        val caps = RulesStore.capabilities
        if (caps.location) LocationTracker.ensureStarted(context) else LocationTracker.stop(context)
        applyWebFilter(context, caps)
        // Off means nothing waits for delivery; the listener also stops recording.
        // Only once rules are known: before that, caps reads as all-off.
        if (RulesStore.rulesLoaded && !caps.notifications) NotificationMetaStore.clear(context)
        val comms = if (Consent.commsDue(pushes, caps)) CommsReader.read(context) else null
        val alerts = KeywordAlerts.pending(context)
        val exceptionRequests = ExceptionRequests.pending(context)
        val blockedCategories = BlockedCategories.pending(context)
        // Present (even empty) while location is on: tells the dashboard the phone
        // evaluates zones itself. Null keeps the old dashboard-side evaluation.
        val geofence = if (caps.location) GeofenceStore.pending(context) else null
        // SOS is safety, not a monitored feature: it rides every push.
        val sos = SosSender.pending(context).map { SosEvent(it.id, it.timeMs, it.lat, it.lon) }
        // Only while the parent has both web and history on.
        val visits = if (caps.web && caps.webHistory) DomainHistoryStore.pending(context) else null
        val notifications = if (caps.notifications) NotificationMetaStore.pending(context) else null
        val contentResult = revealContent(context)
        val blockedAttempts = BlockedAttemptStore.pending(context)
        val remoteFrame = remoteFrame(context)
        BypassMonitor.check(context)
        TamperMonitor.check(context)
        val body = SyncProtocol.statusBody(
            token, fg, System.currentTimeMillis() / 1000, usageMs, weekly,
            Consent.location(LocationTracker.lastFix, caps),
            if (caps.location) LocationTracker.availability(context) else null,
            geofence, sos, comms, alerts, tier,
            accessibilityOn, DeviceOwnerTier.paused(context), EnforcementFailures.snapshot(),
            webStatus = WebFilterState.status,
            domainVisits = visits,
            notificationMeta = notifications,
            exceptionRequests = exceptionRequests,
            dataUsage = if (caps.dataUsage) DataUsageReader.today(context) else emptyList(),
            blockedCategories = blockedCategories,
            contentResult = contentResult,
            blockedAttempts = blockedAttempts,
            remoteFrame = remoteFrame,
        )
        OutputStreamWriter(conn.outputStream).use { it.write(body) }
        conn.inputStream.use { it.readBytes() }
        // Counted only once the dashboard took it: a failed comms push (e.g. network
        // not up yet right after boot) is retried next tick, not 5 minutes later.
        pushes++
        // Same for alerts. If the response is lost after the dashboard stored them,
        // they are resent; the dashboard drops the duplicates.
        KeywordAlerts.delivered(context, alerts)
        ExceptionRequests.delivered(context, exceptionRequests)
        BlockedCategories.delivered(context, blockedCategories)
        if (geofence != null) GeofenceStore.delivered(context, geofence.size)
        SosSender.delivered(context, sos.size)
        if (visits != null) DomainHistoryStore.delivered(context)
        if (notifications != null) NotificationMetaStore.delivered(context)
        if (contentResult != null) RulesStore.markContentAnswered(contentResult.id)
        if (blockedAttempts.isNotEmpty()) BlockedAttemptStore.delivered(context)
        if (remoteFrame != null) RulesStore.markRemoteAnswered(remoteFrame.id)
    }

    /**
     * Answers the one pending remote session request with one still.
     * Media lives only in this value until the push finishes.
     */
    private fun remoteFrame(context: Context): RemoteFrame? {
        val request = RulesStore.remoteRequest ?: return null
        if (!RulesStore.remoteSessionConsent || request.expiresAtMs <= System.currentTimeMillis()) {
            return RemoteFrame(request.id, request.kind, "", "", 0, false)
        }
        RemoteSessionNotice.show(context, request.kind)
        val media = try {
            when (request.kind) {
                "camera_front", "camera_back" -> CameraSnapshot.capture(context, request.kind == "camera_front")
                "microphone" -> AudioClip.capture(context)
                "screen" -> AppMonitorAccessibilityService.instance?.captureScreenJpeg()
                else -> null
            }
        } finally {
            RemoteSessionNotice.hide(context)
        } ?: return RemoteFrame(request.id, request.kind, "", "", 0, false)
        if (media.size > MAX_REMOTE_BYTES) {
            return RemoteFrame(request.id, request.kind, "", "", 0, false)
        }
        val mime = if (request.kind == "microphone") "audio/wav" else "image/jpeg"
        val data = Base64.encodeToString(media, Base64.NO_WRAP)
        return RemoteFrame(request.id, request.kind, mime, data, media.size.toLong(), true)
    }

    /**
     * Answers the one pending reveal request. The body lives only in this
     * value, never on disk beyond the encrypted notification store.
     */
    private fun revealContent(context: Context): ContentResult? {
        val request = RulesStore.contentRequest
        val result = SyncProtocol.revealResult(
            request,
            RulesStore.messageContentConsent,
            System.currentTimeMillis(),
        ) { pending ->
            when (pending.kind) {
                "sms" -> CommsReader.readMessageBody(context, pending.recordId)
                "notification" -> NotificationContentStore.read(context, pending.recordId)
                else -> null
            }
        }
        return result
    }

    /**
     * Applies the last rules pulled before this process started, so blocks, limits
     * and call rules hold after a restart away from the dashboard. No-op once rules
     * are known.
     */
    @Synchronized
    fun loadCachedRules(context: Context) {
        if (RulesStore.rulesLoaded) return
        val json = RulesStore.loadRules(context) ?: return
        if (!applyRules(json, context)) {
            Log.w(TAG, "Ignoring unreadable cached rules; waiting for the next sync")
        }
    }

    /** False once the dashboard has released this phone (the parent unpaired it). */
    // Caught on its own so a policy error can't stop syncing.
    private fun applyDeviceOwnerPolicies(context: Context) {
        try {
            val hasReleaseCode = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE).getString(KEY_RELEASE_CODE, null) != null
            val failed = DeviceOwnerTier.enforce(context, hasReleaseCode)
            EnforcementFailures.retain("suspend_refused", failed)
            failed.forEach { EnforcementFailures.report("suspend_refused", it) }
            EnforcementFailures.resolve("suspend_error")
        } catch (e: Exception) {
            EnforcementFailures.report("suspend_error")
            Log.w(TAG, "Device Owner policies failed; retrying next tick", e)
        }
    }

    private fun pullRules(host: String, port: Int, token: String, pin: String, context: Context): Boolean {
        // token is server-generated hex (gen_token), so it needs no query escaping.
        val conn = (URL("https://$host:$port/rules?token=$token").openConnection() as HttpURLConnection).apply {
            requestMethod = "GET"
            connectTimeout = 5000
            readTimeout = 5000
        }
        TlsPinning.applyPinned(conn, pin)
        if (conn.responseCode == HttpURLConnection.HTTP_GONE) {
            val body = conn.errorStream?.bufferedReader()?.use { it.readText() }.orEmpty()
            val code = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE).getString(KEY_RELEASE_CODE, null)
            if (SyncProtocol.isRelease(body, code)) {
                unpairedByParent(context)
                return false
            }
        }
        val response = conn.inputStream.bufferedReader().use { it.readText() } // throws on any other error
        if (applyRules(response, context)) {
            RulesStore.saveRules(context, response)
        }
        return true
    }

    /** Gives the phone back: no Device Owner tier, no rules, no pairing, no alerts left for a future dashboard. */
    private fun unpairedByParent(context: Context) {
        DeviceOwnerTier.release(context)
        RemoteNode.clear(context)
        RemoteKeyStore.clear(context)
        remote.reset()
        context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE).edit().clear().apply()
        RulesStore.wipe(context)
        RulesStore.clear()
        RulesStore.rulesLoaded = true
        GeofenceStore.clear(context)
        SosSender.clear(context)
        KeywordAlerts.delivered(context, KeywordAlerts.pending(context))
        ExceptionRequests.clear(context)
        BlockedCategories.clear(context)
        ChatEvidenceStore.deleteAll(context)
        NotificationContentStore.deleteAll(context)
        Log.i(TAG, "Unpaired by the parent: rules lifted, Device Owner tier released")
    }

    /**
     * Hands one payload to the shared engine. Returns false when the payload is
     * invalid: the last good rules stay in force and the caller must not cache it.
     */
    @Synchronized
    private fun applyRules(json: String, context: Context): Boolean {
        val wasLoaded = RulesStore.rulesLoaded
        val before = RulesStore.capabilities
        val contentBefore = RulesStore.messageContentConsent
        val accepted = RulesStore.replace(json)
        if (!accepted) {
            Log.w(TAG, "Rules rejected; keeping the last good set")
            EnforcementFailures.report("rules_rejected")
            return false
        }
        EnforcementFailures.resolve("rules_rejected")
        RulesStore.rulesLoaded = true
        ChatEvidenceStore.deleteBefore(context, RulesStore.chatEvidenceWipeBeforeMs)
        if (contentBefore && !RulesStore.messageContentConsent) NotificationContentStore.deleteAll(context)
        if (!wasLoaded || RulesStore.capabilities != before) SyncForegroundService.showNotice(context)
        return true
    }
}
