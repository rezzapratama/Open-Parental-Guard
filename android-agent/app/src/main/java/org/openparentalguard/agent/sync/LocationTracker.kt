package org.openparentalguard.agent.sync

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.location.Location
import android.location.LocationListener
import android.location.LocationManager
import android.os.Build
import android.os.Bundle
import android.os.Looper
import androidx.core.content.ContextCompat

private const val MIN_UPDATE_INTERVAL_MS = 60_000L
private const val MIN_UPDATE_DISTANCE_M = 50f
private const val MS_PER_SECOND = 1000L

/**
 * Keeps the latest location fix for /status. Uses the platform LocationManager
 * (GPS + network providers), so there is no Play Services dependency. The sync
 * foreground service declares the location type while the parent has location on,
 * and reporting while backgrounded still needs "Allow all the time"
 * (ACCESS_BACKGROUND_LOCATION) on Android 10+.
 */
object LocationTracker {
    @Volatile var lastFix: LocationFix? = null
        private set

    /** Called on every accepted fix; geofence evaluation hangs off this. */
    @Volatile var onFix: ((LocationFix) -> Unit)? = null

    @Volatile private var registered = false

    // An explicit object, not a lambda: before API 30 the other three callbacks
    // are abstract, so a SAM lambda would crash with AbstractMethodError there.
    private val listener = object : LocationListener {
        override fun onLocationChanged(location: Location) = record(location)
        override fun onProviderEnabled(provider: String) {}
        override fun onProviderDisabled(provider: String) {}

        @Deprecated("Abstract before API 30, so it must be implemented for minSdk 26")
        override fun onStatusChanged(provider: String?, status: Int, extras: Bundle?) {}
    }

    /** Idempotent; called every sync tick so a permission granted after start-up takes effect. */
    fun ensureStarted(context: Context) {
        if (registered || !hasPermission(context)) return
        val lm = context.getSystemService(LocationManager::class.java) ?: return
        val providers = lm.allProviders.filter {
            it == LocationManager.GPS_PROVIDER || it == LocationManager.NETWORK_PROVIDER
        }
        try {
            for (p in providers) {
                lm.getLastKnownLocation(p)?.let(::record)
                lm.requestLocationUpdates(
                    p, MIN_UPDATE_INTERVAL_MS, MIN_UPDATE_DISTANCE_M, listener, Looper.getMainLooper(),
                )
            }
            registered = providers.isNotEmpty()
        } catch (e: SecurityException) {
            // Permission revoked between the check and the call; retried next tick.
        }
    }

    /** Stops listening (and so Android's location indicator) once the parent turns location off. */
    fun stop(context: Context) {
        if (!registered) return
        context.getSystemService(LocationManager::class.java)?.removeUpdates(listener)
        registered = false
        lastFix = null
    }

    /** Why location is or is not flowing, for the dashboard. */
    fun availability(context: Context): String = when {
        !hasPermission(context) -> "no_permission"
        !providersEnabled(context) -> "disabled"
        else -> "ok"
    }

    private fun hasPermission(context: Context) =
        listOf(Manifest.permission.ACCESS_FINE_LOCATION, Manifest.permission.ACCESS_COARSE_LOCATION).any {
            ContextCompat.checkSelfPermission(context, it) == PackageManager.PERMISSION_GRANTED
        }

    private fun providersEnabled(context: Context): Boolean {
        val lm = context.getSystemService(LocationManager::class.java) ?: return false
        return listOf(LocationManager.GPS_PROVIDER, LocationManager.NETWORK_PROVIDER)
            .any { lm.isProviderEnabled(it) }
    }

    private fun record(location: Location) {
        val fixSec = location.time / MS_PER_SECOND
        if ((lastFix?.timeSec ?: Long.MIN_VALUE) > fixSec) return // keep the newer fix
        lastFix = LocationFix(
            location.latitude,
            location.longitude,
            location.accuracy.toDouble(),
            fixSec,
            !isMock(location),
        )
        onFix?.invoke(lastFix!!)
    }

    private fun isMock(location: Location): Boolean =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            location.isMock
        } else {
            @Suppress("DEPRECATION")
            location.isFromMockProvider
        }
}
