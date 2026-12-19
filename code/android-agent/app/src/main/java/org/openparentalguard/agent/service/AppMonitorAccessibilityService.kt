package org.openparentalguard.agent.service

import android.accessibilityservice.AccessibilityService
import android.app.KeyguardManager
import android.content.BroadcastReceiver
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.graphics.Bitmap
import android.os.Build
import android.os.Handler
import android.os.HandlerThread
import android.os.Looper
import android.os.PowerManager
import android.os.SystemClock
import android.provider.Settings
import android.util.Log
import android.view.Display
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeInfo
import android.view.accessibility.AccessibilityWindowInfo
import android.widget.Toast
import androidx.core.content.ContextCompat
import java.io.ByteArrayOutputStream
import java.time.LocalDateTime
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import org.openparentalguard.agent.sync.BlockedCategories
import org.openparentalguard.agent.sync.ChatEvidenceStore
import org.openparentalguard.agent.sync.EnforcementFailures
import org.openparentalguard.agent.sync.KeywordAlert
import org.openparentalguard.agent.sync.KeywordAlerts
import org.openparentalguard.agent.sync.RulesStore
import org.openparentalguard.agent.sync.SyncClient
import org.openparentalguard.agent.sync.UsageLedger
import org.openparentalguard.agent.sync.UsageStatsReader
import org.openparentalguard.agent.sync.weekdayOf
import org.openparentalguard.agent.ui.BlockActivity
import uniffi.opg_core.AppAction

/**
 * Reports the foreground app into RulesStore (for status sync) and enforces the
 * dashboard's rules: a blocked or over-budget app is sent home, a blocked
 * website in a supported browser is navigated away from (read from its URL bar),
 * and the parent's watched words are matched against the text on screen.
 */
class AppMonitorAccessibilityService : AccessibilityService() {
    private val handler = Handler(Looper.getMainLooper())
    private var scanPending = false // main thread only, like every callback here
    private val scanScreen = Runnable {
        scanPending = false
        matchScreenText()
    }

    // Enforcement reads a day of usage events; off the main thread, so screen events never wait on it.
    private val enforcer = HandlerThread("enforce").apply { start() }
    private val enforcerHandler = Handler(enforcer.looper)
    // Enforcer thread only: kapan peringatan terakhir tampil per aplikasi.
    private val warnedAt = HashMap<String, Long>()
    private var screenReceiverOn = false // main thread only

    // Catches what no window event announces: the daily budget running out mid-session,
    // or a block arriving by sync while the app is open.
    private val recheck = object : Runnable {
        override fun run() {
            countUsage().firstOrNull { enforce(it) }
            enforcerHandler.postDelayed(this, RECHECK_MS)
        }
    }

    // The tick pauses while the phone sleeps, so screen on, off and unlock each take a look and
    // restart its 15 s: the ledger then counts sessions from their real start and end. The look
    // runs here, not queued behind enforcement, which could let the phone sleep before it.
    private val screenChange = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            countUsage()
            enforcerHandler.removeCallbacks(recheck)
            enforcerHandler.post(recheck)
        }
    }

    // A window coming or going is a look too, once they settle: the app under the lock screen
    // reappears after an unlock without an event of its own.
    private val windowsSettled = Runnable {
        enforcerHandler.removeCallbacks(recheck)
        enforcerHandler.post(recheck)
    }

    /** Looks at the screen for UsageLedger (nothing on it while off or locked); the apps on it. */
    private fun countUsage(): List<String> {
        val apps = appsOnScreen().filter { it != packageName }
        val inUse = getSystemService(PowerManager::class.java)?.isInteractive == true &&
            getSystemService(KeyguardManager::class.java)?.isKeyguardLocked != true
        UsageLedger.tick(this, if (inUse) apps else emptyList())
        return apps
    }

    override fun onServiceConnected() {
        super.onServiceConnected()
        instance = this
        enforcerHandler.removeCallbacks(recheck)
        enforcerHandler.post(recheck)
        val screen = IntentFilter().apply {
            addAction(Intent.ACTION_SCREEN_ON)
            addAction(Intent.ACTION_SCREEN_OFF)
            addAction(Intent.ACTION_USER_PRESENT)
        }
        if (!screenReceiverOn) {
            // Exported: SystemUI sends USER_PRESENT from its own uid, which a not-exported receiver
            // never gets. All three are protected broadcasts, so no app can fake them.
            ContextCompat.registerReceiver(this, screenChange, screen, ContextCompat.RECEIVER_EXPORTED)
            screenReceiverOn = true
        }
        SyncClient.loadCachedRules(this) // enforce from the first event, before the sync service is up
        ContextCompat.startForegroundService(this, Intent(this, SyncForegroundService::class.java))
    }

    override fun onDestroy() {
        instance = null
        if (screenReceiverOn) unregisterReceiver(screenChange)
        handler.removeCallbacks(scanScreen)
        handler.removeCallbacks(windowsSettled)
        enforcer.quitSafely()
        super.onDestroy()
    }

    override fun onAccessibilityEvent(event: AccessibilityEvent?) {
        event ?: return
        if (event.eventType == AccessibilityEvent.TYPE_WINDOWS_CHANGED) {
            handler.removeCallbacks(windowsSettled)
            handler.postDelayed(windowsSettled, WINDOWS_SETTLE_MS)
            return
        }
        val packageName = event.packageName?.toString() ?: return
        if (packageName == this.packageName) return

        // On foreground switches only; content-changed events (on for URL reading) would
        // re-run the usage query needlessly. The recheck tick covers an app that stays open.
        if (event.eventType == AccessibilityEvent.TYPE_WINDOW_STATE_CHANGED) {
            val switched = packageName != RulesStore.lastForegroundPackage
            RulesStore.lastForegroundPackage = packageName
            // An app switch is a look for the ledger too, so short sessions count to the second.
            enforcerHandler.post {
                if (switched) countUsage()
                enforce(packageName)
            }
        }

        // One scan per burst of screen changes, taken SCAN_DELAY_MS after it starts:
        // a screen that settles is always read, and nothing runs while it's still.
        if (RulesStore.keywords.isNotEmpty() && !scanPending) {
            scanPending = true
            handler.postDelayed(scanScreen, SCAN_DELAY_MS)
        }

        checkBlockedUrl(packageName)
    }

    /**
     * Every app window on screen: split screen shows two, and the one not focused sends no
     * events. Not lastForegroundPackage alone: that goes stale after the notification shade
     * opens and closes over an app (no event for the app beneath).
     */
    private fun appsOnScreen(): List<String> {
        val apps = windows.filter { it.type == AccessibilityWindowInfo.TYPE_APPLICATION }
            .mapNotNull { it.root?.packageName?.toString() }
        return apps.ifEmpty { listOfNotNull(rootInActiveWindow?.packageName?.toString() ?: RulesStore.lastForegroundPackage) }
    }

    /** Sends a blocked, over-budget or downtime app home; true if it did. Enforcer thread only. */
    private fun enforce(pkg: String): Boolean {
        val engine = RulesStore.policy ?: return false
        val rules = RulesStore.rules() ?: return false
        val now = LocalDateTime.now()
        val usedMs = if (rules.timeLimits.containsKey(pkg)) UsageStatsReader.todayForegroundMs(this, pkg) else 0L
        val decision = engine.decideAppAt(
            pkg,
            usedMs.toULong(),
            (now.hour * 60 + now.minute).toUInt(),
            weekdayOf(now.dayOfWeek),
            SystemClock.elapsedRealtime().toULong(),
            System.currentTimeMillis().toULong(),
        )
        if (decision.action != AppAction.CLOSE) return false
        Log.d(TAG, "Sending $pkg home: ${decision.reason}")
        warnIfDue(pkg, usedMs)
        startActivity(BlockActivity.intent(this, decision.reason.toString().lowercase(), pkg))
        BlockedCategories.record(this, decision.reason.toString())
        if (performGlobalAction(GLOBAL_ACTION_HOME)) {
            EnforcementFailures.resolve("home_failed", pkg)
        } else {
            EnforcementFailures.report("home_failed", pkg)
        }
        return true
    }

    /** Peringatan 5 menit sebelum batas, paling sering sekali per 5 menit per aplikasi. */
    private fun warnIfDue(pkg: String, usedMs: Long) {
        val engine = RulesStore.policy ?: return
        if (!engine.warningDue(pkg, usedMs.toULong())) return
        val now = SystemClock.elapsedRealtime()
        val last = warnedAt[pkg]
        if (last != null && now - last < WARN_INTERVAL_MS) return
        warnedAt[pkg] = now
        handler.post {
            Toast.makeText(this, "Waktu aplikasi ini tinggal 5 menit.", Toast.LENGTH_LONG).show()
        }
    }

    /** Matches the active window's text against the keywords; queues alerts, never the text. */
    private fun matchScreenText() {
        val keywords = RulesStore.keywords
        if (keywords.isEmpty()) return
        val engine = RulesStore.policy ?: return
        val root = rootInActiveWindow ?: return
        val app = root.packageName?.toString() ?: return
        if (app == packageName) return
        val (typed, seen) = screenText(root)
        val typedHits = engine.findKeywords(typed).filter { it in keywords }
        val seenHits = engine.findKeywords(seen).filter { it in keywords } - typedHits.toSet()
        val now = System.currentTimeMillis()
        val alerts = typedHits.map { KeywordAlert(it, KeywordAlert.KIND_TYPED, app, "", now) } +
            seenHits.map { KeywordAlert(it, KeywordAlert.KIND_SEEN, app, "", now) }
        if (alerts.isNotEmpty()) {
            KeywordAlerts.report(this, alerts)
            val hit = typedHits.firstOrNull() ?: seenHits.firstOrNull()
            if (hit != null && app in AI_CHAT_APPS && RulesStore.chatEvidenceConsent) {
                captureEvidence(app, hit)
            }
        }
    }

    /**
     * Satu tangkapan layar saat kata kunci cocok di aplikasi obrolan AI dan
     * consent aktif. Gambar disimpan terenkripsi lokal; tidak dikirim ke mana pun.
     */
    private fun captureEvidence(app: String, keyword: String) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R) return
        takeScreenshot(Display.DEFAULT_DISPLAY, mainExecutor, object : TakeScreenshotCallback {
            override fun onSuccess(result: ScreenshotResult) {
                val buffer = result.hardwareBuffer
                val bitmap = try {
                    Bitmap.wrapHardwareBuffer(buffer, result.colorSpace)
                        ?.copy(Bitmap.Config.ARGB_8888, false)
                } finally {
                    buffer.close()
                }
                if (bitmap == null) return
                val jpeg = ByteArrayOutputStream().use { out ->
                    bitmap.compress(Bitmap.CompressFormat.JPEG, 70, out)
                    bitmap.recycle()
                    out.toByteArray()
                }
                ChatEvidenceStore.capture(this@AppMonitorAccessibilityService, app, keyword, jpeg)
            }

            override fun onFailure(errorCode: Int) {
                Log.w(TAG, "Screenshot failed: $errorCode")
            }
        })
    }

    /**
     * Visible text of a window, split into what the child typed (editable fields)
     * and everything else. Password fields are skipped; hint text counts as seen.
     */
    private fun screenText(root: AccessibilityNodeInfo): Pair<String, String> {
        val typed = StringBuilder()
        val seen = StringBuilder()
        val queue = ArrayDeque<AccessibilityNodeInfo>().apply { add(root) }
        var visited = 0
        while (queue.isNotEmpty() && visited < MAX_SCAN_NODES) {
            val node = queue.removeFirst()
            visited++
            if (node.isVisibleToUser && !node.isPassword) {
                // A line break between nodes, so two labels never join into one word.
                val out = if (node.isEditable && !node.isShowingHintText) typed else seen
                node.text?.let { out.append(it).append('\n') }
                node.contentDescription?.let { seen.append(it).append('\n') }
            }
            for (i in 0 until node.childCount) node.getChild(i)?.let(queue::add)
        }
        return typed.toString() to seen.toString()
    }

    /** Reads a supported browser's URL bar; if the host is blocked, navigates back. */
    private fun checkBlockedUrl(packageName: String) {
        if (RulesStore.blockedDomains.isEmpty()) return
        val engine = RulesStore.policy ?: return
        val urlBarId = BROWSER_URL_BAR_IDS[packageName] ?: return
        val text = rootInActiveWindow
            ?.findAccessibilityNodeInfosByViewId(urlBarId)
            ?.firstOrNull { it.text != null }
            ?.text?.toString()
            ?: return
        val decision = engine.checkDomain(text)
        if (decision.blocked) {
            Log.d(TAG, "Blocking restricted site: ${decision.host}")
            performGlobalAction(GLOBAL_ACTION_BACK)
            val host = decision.matchedDomain ?: decision.host
            val category = decision.category
            val label = if (category.isNullOrEmpty()) {
                "Site blocked by Parental Guard: $host"
            } else {
                "Site blocked by Parental Guard: $host ($category)"
            }
            Toast.makeText(this, label, Toast.LENGTH_SHORT).show()
        }
    }

    override fun onInterrupt() {}

    override fun onUnbind(intent: Intent?): Boolean {
        instance = null
        EnforcementFailures.report("accessibility_off")
        return super.onUnbind(intent)
    }

    /**
     * One JPEG of the current screen, only when a parent request is active.
     * Returns null before Android 11 or when the system refuses.
     */
    fun captureScreenJpeg(): ByteArray? {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R) return null
        val latch = CountDownLatch(1)
        var result: ByteArray? = null
        takeScreenshot(
            android.view.Display.DEFAULT_DISPLAY,
            mainExecutor,
            object : TakeScreenshotCallback {
                override fun onSuccess(screenshot: ScreenshotResult) {
                    try {
                        val bitmap = android.graphics.Bitmap.wrapHardwareBuffer(
                            screenshot.hardwareBuffer,
                            screenshot.colorSpace,
                        )
                        if (bitmap != null) {
                            val out = java.io.ByteArrayOutputStream()
                            bitmap.compress(android.graphics.Bitmap.CompressFormat.JPEG, 70, out)
                            result = out.toByteArray()
                            bitmap.recycle()
                        }
                    } finally {
                        screenshot.hardwareBuffer.close()
                        latch.countDown()
                    }
                }

                override fun onFailure(errorCode: Int) {
                    latch.countDown()
                }
            },
        )
        latch.await(5, TimeUnit.SECONDS)
        return result
    }

    companion object {
        /** The bound service, or null. Used for a parent-requested screen still. */
        @Volatile
        var instance: AppMonitorAccessibilityService? = null
            private set
        /**
         * Whether this service is switched on in Settings: read from the list the child edits, not
         * from what is bound right now (nor ACCESSIBILITY_ENABLED, which Android derives from what is
         * bound), so a restart or reboot doesn't look like it.
         */
        fun isOn(context: Context): Boolean {
            val me = ComponentName(context, AppMonitorAccessibilityService::class.java)
            return Settings.Secure.getString(context.contentResolver, Settings.Secure.ENABLED_ACCESSIBILITY_SERVICES).orEmpty()
                .split(':').any { ComponentName.unflattenFromString(it) == me }
        }

        private const val TAG = "AppMonitorService"
        /// Aplikasi obrolan AI yang boleh memicu bukti tangkapan layar.
        private val AI_CHAT_APPS = setOf(
            "com.openai.chatgpt",
            "com.google.android.apps.bard",
            "com.anthropic.claude",
            "ai.perplexity.app.android",
            "com.microsoft.copilot",
            "com.google.android.googlequicksearchbox",
        )
        private const val SCAN_DELAY_MS = 1_500L
        private const val WINDOWS_SETTLE_MS = 300L
        private const val RECHECK_MS = 15_000L
        private const val WARN_INTERVAL_MS = 5 * 60_000L

        // Bounds one scan on huge screens (long feeds); a normal screen has a few hundred.
        private const val MAX_SCAN_NODES = 2_000

        /** Chromium-family browsers expose the address bar as "<pkg>:id/url_bar".
         *  Firefox, Samsung Internet and Opera use other ids — unsupported for now. */
        private val BROWSER_URL_BAR_IDS = mapOf(
            "com.android.chrome" to "com.android.chrome:id/url_bar",
            "com.chrome.beta" to "com.chrome.beta:id/url_bar",
            "com.chrome.dev" to "com.chrome.dev:id/url_bar",
            "com.brave.browser" to "com.brave.browser:id/url_bar",
            "com.microsoft.emmx" to "com.microsoft.emmx:id/url_bar",
        )
    }
}
