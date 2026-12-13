package org.openparentalguard.agent.sync

import android.content.Context
import android.util.Log
import java.io.OutputStreamWriter
import java.net.HttpURLConnection
import java.net.URL
import org.json.JSONException
import org.openparentalguard.agent.pairing.TlsPinning
import org.openparentalguard.agent.service.AppMonitorAccessibilityService
import org.openparentalguard.agent.service.SyncForegroundService

private const val PREFS_NAME = "pairing"
private const val KEY_RELEASE_CODE = "release_code"
private const val RULES_PREFS_NAME = "rules_cache"
private const val KEY_RULES = "rules_json"
private const val TAG = "SyncClient"
private const val POLL_INTERVAL_MS = 30_000L

/**
 * Periodically pushes this device's status and pulls the blocked-app list
 * from the desktop dashboard, over the same LAN pairing connection. Runs on
 * a plain background thread for the process's lifetime — not a foreground
 * service, so polling stops if Android kills the process while backgrounded.
 */
object SyncClient {
    @Volatile private var started = false
    private var pushes = 0 // only the sync thread touches it

    fun isPaired(context: Context): Boolean =
        context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE).getString("token", null) != null

    fun start(context: Context) {
        loadCachedRules(context)
        if (started) return
        started = true
        val prefs = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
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
                try {
                    val token = prefs.getString("token", null)
                    val host = prefs.getString("host", null)
                    val port = prefs.getString("port", null)?.toIntOrNull()
                    val hasReleaseCode = prefs.getString(KEY_RELEASE_CODE, null) != null
                    val pin = prefs.getString("cert_pin", null)
                    // Fail closed: only sync once a cert is pinned, never over an unpinned (accept-any) connection.
                    val pinned = pin?.takeIf { TlsPinning.pinnedSyncAllowed(it) }
                    if (token != null && pinned == null) {
                        Log.w(TAG, "Paired before sec1 (no pinned cert) — re-pair to enable encrypted sync")
                    }
                    // Rules first: their answer is where an unpaired phone learns it was released.
                    if (token != null && host != null && port != null && pinned != null &&
                        pullRules(host, port, token, pinned, context)) {
                        // Before the push, so the status names what this tick's rules paused.
                        applyDeviceOwnerPolicies(context)
                        policiesApplied = true
                        pushStatus(host, port, token, pinned, context, DeviceOwnerTier.tier(context, hasReleaseCode))
                    }
                } catch (e: Exception) {
                    // LAN hiccup or dashboard offline; just retry next tick. Logged, because
                    // a bug in building the push lands here too and is invisible otherwise.
                    Log.w(TAG, "Sync failed; retrying next tick", e)
                }
                // Also with the dashboard unreachable: limits still run out and Accessibility can still go off.
                if (!policiesApplied) applyDeviceOwnerPolicies(context)
                Thread.sleep(POLL_INTERVAL_MS)
            }
        }.start()
    }

    private fun pushStatus(host: String, port: Int, token: String, pin: String, context: Context, tier: String) {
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
        val comms = if (Consent.commsDue(pushes, caps)) CommsReader.read(context) else null
        val alerts = KeywordAlerts.pending(context)
        val body = SyncProtocol.statusBody(
            token, fg, System.currentTimeMillis() / 1000, usageMs, weekly,
            Consent.location(LocationTracker.lastFix, caps), comms, alerts, tier,
            AppMonitorAccessibilityService.isOn(context), DeviceOwnerTier.paused(context),
        )
        OutputStreamWriter(conn.outputStream).use { it.write(body) }
        conn.inputStream.use { it.readBytes() }
        // Counted only once the dashboard took it: a failed comms push (e.g. network
        // not up yet right after boot) is retried next tick, not 5 minutes later.
        pushes++
        // Same for alerts. If the response is lost after the dashboard stored them,
        // they are resent; the dashboard drops the duplicates.
        KeywordAlerts.delivered(context, alerts)
    }

    /**
     * Applies the last rules pulled before this process started, so blocks, limits
     * and call rules hold after a restart away from the dashboard. No-op once rules
     * are known.
     */
    @Synchronized
    fun loadCachedRules(context: Context) {
        if (RulesStore.rulesLoaded) return
        val json = context.getSharedPreferences(RULES_PREFS_NAME, Context.MODE_PRIVATE).getString(KEY_RULES, null) ?: return
        try {
            applyRules(json, context)
        } catch (e: JSONException) {
            Log.w(TAG, "Ignoring unreadable cached rules", e)
        }
    }

    /** False once the dashboard has released this phone (the parent unpaired it). */
    // Caught on its own so a policy error can't stop syncing.
    private fun applyDeviceOwnerPolicies(context: Context) {
        try {
            val hasReleaseCode = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE).getString(KEY_RELEASE_CODE, null) != null
            DeviceOwnerTier.enforce(context, hasReleaseCode)
        } catch (e: Exception) {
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
        applyRules(response, context)
        context.getSharedPreferences(RULES_PREFS_NAME, Context.MODE_PRIVATE).edit().putString(KEY_RULES, response).apply()
        return true
    }

    /** Gives the phone back: no Device Owner tier, no rules, no pairing, no alerts left for a future dashboard. */
    private fun unpairedByParent(context: Context) {
        DeviceOwnerTier.release(context)
        context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE).edit().clear().apply()
        context.getSharedPreferences(RULES_PREFS_NAME, Context.MODE_PRIVATE).edit().clear().apply()
        applyRules("{}", context)
        KeywordAlerts.delivered(context, KeywordAlerts.pending(context))
        Log.i(TAG, "Unpaired by the parent: rules lifted, Device Owner tier released")
    }

    @Synchronized
    private fun applyRules(json: String, context: Context) {
        // Parse everything before assigning: malformed JSON throws here and the
        // last-known rules stay, rather than a half-updated set.
        val blocked = SyncProtocol.parseBlockedPackages(json)
        val limits = SyncProtocol.parseTimeLimits(json)
        val domains = SyncProtocol.parseBlockedDomains(json)
        val keywords = SyncProtocol.parseKeywords(json)
        val calls = SyncProtocol.parseCallRules(json)
        val caps = SyncProtocol.parseCapabilities(json)
        val changed = caps != RulesStore.capabilities || !RulesStore.rulesLoaded
        RulesStore.blockedPackages = blocked
        RulesStore.timeLimits = limits
        RulesStore.blockedDomains = domains
        RulesStore.keywords = Consent.keywords(keywords, caps)
        RulesStore.callRules = calls
        RulesStore.capabilities = caps
        RulesStore.rulesLoaded = true
        if (changed) SyncForegroundService.showNotice(context)
    }
}
