package org.openparentalguard.agent.sync

import android.app.admin.DevicePolicyManager
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.SystemClock
import android.os.UserManager
import android.provider.Settings
import java.time.LocalDateTime
import org.openparentalguard.agent.service.AppMonitorAccessibilityService
import org.openparentalguard.agent.service.GuardAdminReceiver
import uniffi.opg_core.AppAction
import uniffi.opg_core.DecisionReason

/**
 * The optional Device Owner tier (enf3): when the agent is device owner and paired with a
 * release code, the child can't force-stop it, clear its data, boot into safe mode (which
 * runs no third-party apps), add another user, factory-reset from Settings or change the
 * date and time. Blocked apps, and apps past their daily limit, are suspended, so they stay
 * closed even with the agent's Accessibility service off. An active device owner can't be
 * uninstalled at all. The tier ends only when the dashboard that paired the phone sends its
 * release code back (SyncClient), so a look-alike server can't end it.
 */
object DeviceOwnerTier {
    const val ACCESSIBILITY = "accessibility"
    const val DEVICE_OWNER = "device_owner"

    /** Device owner without a release code (paired by an older dashboard, or not paired yet): protections stay off. */
    const val DEVICE_OWNER_INACTIVE = "device_owner_inactive"

    private const val PREFS = "device_owner"
    private const val KEY_PAUSED = "paused"

    // Shown on the dialog a suspended app opens instead of itself.
    private const val SUPPORT_MESSAGE = "Paused by your parent with Pagari Saja."

    private val RESTRICTIONS = buildList {
        add(UserManager.DISALLOW_SAFE_BOOT)
        add(UserManager.DISALLOW_FACTORY_RESET)
        add(UserManager.DISALLOW_ADD_USER)
        // A new date or time zone would start the day's screen-time count over.
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) add(UserManager.DISALLOW_CONFIG_DATE_TIME)
    }

    // Protections only with a release code: without one, nothing could ever lift them.
    fun tierOf(isDeviceOwner: Boolean, hasReleaseCode: Boolean): String = when {
        !isDeviceOwner -> ACCESSIBILITY
        hasReleaseCode -> DEVICE_OWNER
        else -> DEVICE_OWNER_INACTIVE
    }

    fun tier(context: Context, hasReleaseCode: Boolean): String = tierOf(isDeviceOwner(context), hasReleaseCode)

    /** The apps this tier keeps suspended right now. */
    fun paused(context: Context): Set<String> = prefs(context).getStringSet(KEY_PAUSED, null).orEmpty().toSet()

    /** Idempotent, run every sync tick: the policies land within one tick of pairing and return if reset.
     *  Returns the packages Android refused to suspend. */
    fun enforce(context: Context, hasReleaseCode: Boolean): Set<String> {
        if (tier(context, hasReleaseCode) != DEVICE_OWNER) return emptySet()
        val (dpm, admin) = policyManager(context)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            dpm.setUserControlDisabledPackages(admin, listOf(context.packageName))
            dpm.setAutoTimeEnabled(admin, true)
            dpm.setAutoTimeZoneEnabled(admin, true)
        } else {
            @Suppress("DEPRECATION")
            dpm.setAutoTimeRequired(admin, true)
            // Not locked before Android 9 (no DISALLOW_CONFIG_DATE_TIME): set back every tick instead.
            dpm.setGlobalSetting(admin, Settings.Global.AUTO_TIME_ZONE, "1")
        }
        RESTRICTIONS.forEach { dpm.addUserRestriction(admin, it) }
        dpm.setShortSupportMessage(admin, SUPPORT_MESSAGE)
        return if (RulesStore.rulesLoaded) suspendApps(context, dpm, admin) else emptySet() // no rules yet must not lift any
    }

    /** Suspends what the shared policy engine names and lifts what it suspended before and no longer does. */
    private fun suspendApps(context: Context, dpm: DevicePolicyManager, admin: ComponentName): Set<String> {
        val engine = RulesStore.policy ?: return emptySet()
        val rules = RulesStore.rules() ?: return emptySet()
        val used by lazy { UsageStatsReader.today(context).perApp }
        val canCount = AppMonitorAccessibilityService.isOn(context)
        val now = LocalDateTime.now()
        val minute = (now.hour * 60 + now.minute).toUInt()
        val weekday = weekdayOf(now.dayOfWeek)
        val monotonic = SystemClock.elapsedRealtime().toULong()
        val nowMs = System.currentTimeMillis().toULong()
        val overLimit = rules.timeLimits.keys.filter { pkg ->
            !canCount || engine.decideAppAt(pkg, (used[pkg] ?: 0L).toULong(), minute, weekday, monotonic, nowMs).let {
                it.action == AppAction.CLOSE && it.reason == DecisionReason.TIME_LIMIT_EXCEEDED
            }
        }
        // Never itself, nor the app that turns Accessibility back on (Android before 14 would
        // suspend Settings): with that gone, the rule for Accessibility off could never end.
        val wanted = rules.blockedPackages.toSet() + overLimit -
            context.packageName - accessibilitySettings(context)
        val plan = planSuspension(
            wanted = wanted,
            before = paused(context),
            isSuspended = { isSuspended(dpm, admin, it) },
            // A refusal (not installed, or now the launcher, dialer or a device admin) leaves the app as it was.
            refuse = { ask -> dpm.setPackagesSuspended(admin, ask.toTypedArray(), true).toSet() },
        )
        // Only what no rule wants any more: lifting one Android refused would free an app still blocked.
        if (plan.lift.isNotEmpty()) dpm.setPackagesSuspended(admin, plan.lift.toTypedArray(), false)
        prefs(context).edit().putStringSet(KEY_PAUSED, plan.paused).apply()
        return plan.refused
    }

    internal data class SuspensionPlan(
        val ask: Set<String>,
        val lift: Set<String>,
        val paused: Set<String>,
        val refused: Set<String>,
    )

    /** Pure part of [suspendApps]: what to ask for, what to lift, and what stays recorded as paused. */
    internal fun planSuspension(
        wanted: Set<String>,
        before: Set<String>,
        isSuspended: (String) -> Boolean,
        refuse: (Set<String>) -> Set<String>,
    ): SuspensionPlan {
        // Ask only for those not suspended yet: Android 9-11 rebroadcast and rewrite for each one asked.
        val already = wanted.filterTo(mutableSetOf()) { isSuspended(it) }
        val ask = wanted - already
        val refused = if (ask.isEmpty()) emptySet() else refuse(ask)
        return SuspensionPlan(
            ask = ask,
            lift = before - wanted,
            paused = already + (ask - refused),
            refused = refused,
        )
    }

    /** Lifts every policy, then gives up device owner, so the agent can be uninstalled like any app. */
    fun release(context: Context) {
        if (!isDeviceOwner(context)) return
        val (dpm, admin) = policyManager(context)
        // What it paused, and what the rules name in case that record was lost.
        val paused = paused(context) + RulesStore.blockedPackages + RulesStore.timeLimits.keys
        if (paused.isNotEmpty()) dpm.setPackagesSuspended(admin, paused.toTypedArray(), false)
        prefs(context).edit().clear().apply()
        dpm.setShortSupportMessage(admin, null)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            dpm.setUserControlDisabledPackages(admin, emptyList())
        } else {
            @Suppress("DEPRECATION")
            dpm.setAutoTimeRequired(admin, false)
        }
        RESTRICTIONS.forEach { dpm.clearUserRestriction(admin, it) }
        // Deprecated as "for testing", but it is the one call that hands a phone back without wiping it.
        @Suppress("DEPRECATION")
        dpm.clearDeviceOwnerApp(context.packageName)
    }

    private fun isSuspended(dpm: DevicePolicyManager, admin: ComponentName, pkg: String): Boolean =
        try {
            dpm.isPackageSuspended(admin, pkg)
        } catch (e: PackageManager.NameNotFoundException) {
            false
        }

    private fun accessibilitySettings(context: Context): Set<String> =
        setOfNotNull(context.packageManager.resolveActivity(Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS), 0)?.activityInfo?.packageName)

    private fun isDeviceOwner(context: Context): Boolean =
        context.getSystemService(DevicePolicyManager::class.java).isDeviceOwnerApp(context.packageName)

    private fun policyManager(context: Context) =
        context.getSystemService(DevicePolicyManager::class.java) to ComponentName(context, GuardAdminReceiver::class.java)

    private fun prefs(context: Context) = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
}
