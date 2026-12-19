package org.openparentalguard.agent.sync

import android.content.Context
import android.content.Intent
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.provider.Settings
import android.util.Log
import org.openparentalguard.agent.service.WebFilterService
import uniffi.opg_core.BypassSignals
import uniffi.opg_core.bypassCode
import uniffi.opg_core.detectBypass

/**
 * Mengumpulkan sinyal bypass dari sistem lalu menyerahkan keputusannya ke
 * `opg-core`. Hasilnya masuk `EnforcementFailures`, yang ikut setiap push
 * status ke dashboard.
 */
object BypassMonitor {
    private const val TAG = "BypassMonitor"

    fun check(context: Context) {
        val signals = try {
            BypassSignals(
                vpnActive = vpnActiveOutsideGuard(context),
                privateDns = privateDnsEnabled(context),
                proxyConfigured = proxyConfigured(context),
                alternateBrowsers = hiddenBrowsers(context),
                protectionDisabled = !accessibilityEnabled(context),
            )
        } catch (e: Exception) {
            // Kegagalan membaca pengaturan bukan bukti bypass; jangan lapor palsu.
            Log.w(TAG, "Cannot read bypass signals", e)
            return
        }
        val active = detectBypass(signals).map { bypassCode(it) }.toSet()
        for (code in ACTIVE) {
            if (code in active) {
                EnforcementFailures.report(code)
            } else {
                EnforcementFailures.retain(code, emptySet())
            }
        }
    }

    /** Kode yang dikelola modul ini, urut tetap. */
    val ACTIVE = listOf(
        "bypass_vpn",
        "bypass_private_dns",
        "bypass_proxy",
        "bypass_browser",
        "bypass_protection_off",
    )

    private fun vpnActiveOutsideGuard(context: Context): Boolean {
        // Satu VPN aktif per perangkat. Jika VPN kita berjalan, transport VPN itu milik kita.
        if (WebFilterService.isRunning) return false
        val cm = context.getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager ?: return false
        return cm.allNetworks.any { network ->
            cm.getNetworkCapabilities(network)?.hasTransport(NetworkCapabilities.TRANSPORT_VPN) == true
        }
    }

    private fun privateDnsEnabled(context: Context): Boolean {
        val mode = Settings.Global.getString(context.contentResolver, "private_dns_mode") ?: return false
        return mode == "hostname" || mode == "opportunistic"
    }

    private fun proxyConfigured(context: Context): Boolean {
        if (!System.getProperty("http.proxyHost").isNullOrEmpty()) return true
        val proxy = Settings.Global.getString(context.contentResolver, Settings.Global.HTTP_PROXY)
        return !proxy.isNullOrEmpty()
    }

    /** Browser yang bisa membuka web tetapi tidak muncul di launcher. */
    private fun hiddenBrowsers(context: Context): List<String> {
        val pm = context.packageManager
        val intent = Intent(Intent.ACTION_VIEW, android.net.Uri.parse("https://example.com"))
        val handlers = pm.queryIntentActivities(intent, 0).map { it.activityInfo.packageName }.toSortedSet()
        return handlers
            .filter { it != context.packageName && pm.getLaunchIntentForPackage(it) == null }
            .take(8)
    }

    private fun accessibilityEnabled(context: Context): Boolean {
        val enabled = Settings.Secure.getString(
            context.contentResolver,
            Settings.Secure.ENABLED_ACCESSIBILITY_SERVICES,
        ) ?: return false
        val expected = "${context.packageName}/${context.packageName}.service.AppMonitorAccessibilityService"
        return enabled.split(':').any { it.equals(expected, ignoreCase = true) }
    }
}
