package org.openparentalguard.agent.sync

import android.app.usage.NetworkStatsManager
import android.content.Context
import android.content.pm.PackageManager
import android.net.ConnectivityManager
import android.util.Log
import java.util.Calendar

/** Byte seluler dan Wi-Fi satu aplikasi hari ini. Tanpa isi lalu lintas. */
data class AppDataUsage(
    val packageName: String,
    val mobileBytes: Long,
    val wifiBytes: Long,
    val timeMs: Long,
)

/**
 * Membaca pemakaian data per aplikasi dari sistem.
 *
 * Butuh izin PACKAGE_USAGE_STATS. Tanpa izin, hasilnya kosong: tidak ada tebakan.
 */
object DataUsageReader {
    private const val TAG = "DataUsageReader"
    private const val MAX_ENTRIES = 100

    fun today(context: Context, nowMs: Long = System.currentTimeMillis()): List<AppDataUsage> {
        if (!usageAccessGranted(context)) return emptyList()
        val nsm = context.getSystemService(Context.NETWORK_STATS_SERVICE) as? NetworkStatsManager
            ?: return emptyList()
        val start = startOfDay(nowMs)
        val wifi = query(nsm, ConnectivityManager.TYPE_WIFI, null, start, nowMs)
        val mobile = try {
            query(nsm, ConnectivityManager.TYPE_MOBILE, null, start, nowMs)
        } catch (e: Exception) {
            // Sebagian perangkat membatasi statistik seluler tanpa izin telepon.
            Log.w(TAG, "Mobile data usage unavailable", e)
            emptyMap()
        }
        val pm = context.packageManager
        val packages = (wifi.keys + mobile.keys).mapNotNull { uid ->
            packageForUid(pm, uid)?.let { it to uid }
        }.toMap()
        return packages
            .map { (pkg, uid) ->
                AppDataUsage(pkg, mobile[uid] ?: 0L, wifi[uid] ?: 0L, nowMs)
            }
            .filter { it.mobileBytes > 0 || it.wifiBytes > 0 }
            .sortedByDescending { it.mobileBytes + it.wifiBytes }
            .take(MAX_ENTRIES)
    }

    /** Total byte per UID untuk satu jenis koneksi. */
    private fun query(
        nsm: NetworkStatsManager,
        type: Int,
        subscriberId: String?,
        start: Long,
        end: Long,
    ): Map<Int, Long> {
        val totals = HashMap<Int, Long>()
        val stats = nsm.querySummary(type, subscriberId, start, end)
        use(stats) { bucket ->
            if (bucket.rxBytes + bucket.txBytes > 0) {
                totals.merge(bucket.uid, bucket.rxBytes + bucket.txBytes, Long::plus)
            }
        }
        return totals
    }

    private inline fun use(stats: android.app.usage.NetworkStats, read: (android.app.usage.NetworkStats.Bucket) -> Unit) {
        val bucket = android.app.usage.NetworkStats.Bucket()
        try {
            while (stats.hasNextBucket()) {
                stats.getNextBucket(bucket)
                read(bucket)
            }
        } finally {
            stats.close()
        }
    }

    private fun packageForUid(pm: PackageManager, uid: Int): String? =
        runCatching { pm.getPackagesForUid(uid)?.firstOrNull() }.getOrNull()

    private fun usageAccessGranted(context: Context): Boolean {
        val appOps = context.getSystemService(android.app.AppOpsManager::class.java) ?: return false
        val mode = appOps.unsafeCheckOpNoThrow(
            android.app.AppOpsManager.OPSTR_GET_USAGE_STATS,
            android.os.Process.myUid(),
            context.packageName,
        )
        return mode == android.app.AppOpsManager.MODE_ALLOWED
    }

    private fun startOfDay(nowMs: Long): Long = Calendar.getInstance().apply {
        timeInMillis = nowMs
        set(Calendar.HOUR_OF_DAY, 0)
        set(Calendar.MINUTE, 0)
        set(Calendar.SECOND, 0)
        set(Calendar.MILLISECOND, 0)
    }.timeInMillis
}
