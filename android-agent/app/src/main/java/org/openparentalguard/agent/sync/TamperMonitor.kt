package org.openparentalguard.agent.sync

import android.app.admin.DevicePolicyManager
import android.content.ComponentName
import android.content.Context
import android.provider.Settings
import org.openparentalguard.agent.service.GuardAdminReceiver
import org.openparentalguard.agent.service.WebFilterService

/**
 * Mendeteksi perlindungan yang dimatikan atau dicabut: layanan aksesibilitas
 * mati, admin perangkat dicabut, atau filter web berhenti. Hasil masuk
 * `EnforcementFailures`, sehingga orang tua menerima alert lewat dashboard.
 */
object TamperMonitor {
    const val ACCESSIBILITY_OFF = "accessibility_off"
    const val ADMIN_OFF = "admin_off"
    const val WEB_FILTER_OFF = "web_filter_off"

    private val CODES = listOf(ACCESSIBILITY_OFF, ADMIN_OFF, WEB_FILTER_OFF)

    fun check(context: Context) {
        set(ACCESSIBILITY_OFF, !accessibilityEnabled(context))
        set(ADMIN_OFF, !adminActive(context))
        // Belum dipasangkan berarti filter memang boleh mati.
        set(WEB_FILTER_OFF, SyncClient.isPaired(context) && !WebFilterService.isRunning)
    }

    private fun set(code: String, failing: Boolean) {
        if (failing) EnforcementFailures.report(code) else EnforcementFailures.retain(code, emptySet())
    }

    /** Membersihkan semua kode milik modul ini, misalnya saat perangkat dilepas. */
    fun clear() {
        CODES.forEach { EnforcementFailures.retain(it, emptySet()) }
    }

    private fun adminActive(context: Context): Boolean {
        val dpm = context.getSystemService(Context.DEVICE_POLICY_SERVICE) as? DevicePolicyManager ?: return false
        val component = ComponentName(context, GuardAdminReceiver::class.java)
        return dpm.isAdminActive(component)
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
