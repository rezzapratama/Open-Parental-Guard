package org.openparentalguard.agent

import android.Manifest
import android.app.Activity
import android.app.role.RoleManager
import android.net.VpnService
import android.provider.Settings
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import android.widget.Button
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import android.widget.Toast
import androidx.core.content.ContextCompat
import org.openparentalguard.agent.pairing.PairingClient
import org.openparentalguard.agent.pairing.PairingProtocol
import org.openparentalguard.agent.service.SyncForegroundService
import org.openparentalguard.agent.service.WebFilterService
import org.openparentalguard.agent.sync.RemoteKeyStore
import org.openparentalguard.agent.sync.SosSender

private const val PREFS_NAME = "pairing"
private const val REQ_LOCATION = 1
private const val REQ_COMMS = 2
private const val REQ_CALL_SCREENING = 3
private const val REQ_NOTICE = 4
private const val REQ_SMS = 5
private const val REQ_VPN = 6
private const val REQ_MEDIA = 7
private val COMMS_PERMISSIONS = arrayOf(
    Manifest.permission.READ_CALL_LOG,
    Manifest.permission.READ_SMS,
    Manifest.permission.READ_CONTACTS,
)

/**
 * Pairing/status screen: enter the desktop dashboard's LAN address and
 * pairing code to link this device. QR scanning is a possible later
 * upgrade; manual entry is enough for the MVP.
 */
class MainActivity : Activity() {
    private lateinit var statusView: TextView

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        val prefs = getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        ContextCompat.startForegroundService(this, Intent(this, SyncForegroundService::class.java))
        // sec2: from Android 13 the monitoring notice only shows in the shade once notifications are allowed.
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
            checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
        ) {
            requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), REQ_NOTICE)
        }

        val hostInput = EditText(this).apply { hint = "Dashboard IP (e.g. 192.168.1.10)" }
        val portInput = EditText(this).apply { hint = "Port (e.g. 48219)" }
        val codeInput = EditText(this).apply { hint = "6-digit code" }
        statusView = TextView(this).apply { textSize = 18f } // text set in onResume
        val pairButton = Button(this).apply {
            text = "Pair"
            setOnClickListener {
                val host = hostInput.text.toString().trim()
                val port = portInput.text.toString().trim()
                val code = codeInput.text.toString().trim()
                if (host.isEmpty() || port.isEmpty() || code.isEmpty()) {
                    Toast.makeText(this@MainActivity, "Fill in all fields", Toast.LENGTH_SHORT).show()
                    return@setOnClickListener
                }
                // Read now, not at creation: the dashboard can release the phone while this screen is open.
                val requiredPin = PairingProtocol.pinForPairing(prefs.getString("token", null), prefs.getString("cert_pin", null))
                PairingClient.pair(host, port, code, android.os.Build.MODEL, requiredPin) { result ->
                    if (result.success) {
                        prefs.edit()
                            .putString("token", result.token)
                            .putString("host", host)
                            .putString("port", port)
                            .putString("release_code", result.releaseCode)
                            .putString("cert_pin", result.certPin)
                            .apply()
                        // The dashboard is authoritative for the remote path: drop
                        // the old one, then take what this pairing brought.
                        RemoteKeyStore.clear(this@MainActivity)
                        prefs.edit().remove("remote_host").apply()
                        result.remoteHost?.let { prefs.edit().putString("remote_host", it).apply() }
                        result.remoteAuthKey?.let { RemoteKeyStore.save(this@MainActivity, it) }
                        statusView.text = "Paired with $host"
                    } else {
                        Toast.makeText(this@MainActivity, "Pairing failed: ${result.message}", Toast.LENGTH_LONG).show()
                    }
                }
            }
        }

        val locationButton = Button(this).apply {
            text = "Grant location (Allow all the time)"
            setOnClickListener { requestLocationAccess() }
        }
        val commsButton = Button(this).apply {
            // The label is the disclosure: what is shared, and what never is.
            text = "Share call log, SMS log and contacts (never message text)"
            setOnClickListener { requestCommsAccess() }
        }

        val callsButton = Button(this).apply {
            text = "Let the parent's call rules block incoming calls"
            setOnClickListener { requestCallScreening() }
        }

        val mediaButton = Button(this).apply {
            text = "Allow camera for parent-requested sessions"
            setOnClickListener { requestMediaAccess() }
        }

        val sosButton = Button(this).apply {
            text = "Send SOS to the parent"
            setOnClickListener { sendSos() }
        }

        val webButton = Button(this).apply {
            text = "Turn on web filter"
            setOnClickListener { requestWebFilter() }
        }

        val notificationsButton = Button(this).apply {
            text = "Turn on notification metadata"
            setOnClickListener {
                startActivity(Intent(Settings.ACTION_NOTIFICATION_LISTENER_SETTINGS))
            }
        }

        setContentView(ScrollView(this).apply {
            addView(LinearLayout(this@MainActivity).apply {
                orientation = LinearLayout.VERTICAL
                setPadding(48, 96, 48, 48)
                addView(statusView)
                addView(hostInput)
                addView(portInput)
                addView(codeInput)
                addView(pairButton)
                addView(locationButton)
                addView(commsButton)
                addView(callsButton)
                addView(mediaButton)
                addView(sosButton)
                addView(webButton)
                addView(notificationsButton)
            })
        })
    }

    override fun onResume() {
        super.onResume()
        // Here, not only at creation: the dashboard can unpair the phone while this screen is open.
        val prefs = getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        val host = prefs.getString("host", null)
        statusView.text = if (prefs.getString("token", null) != null && host != null) {
            "Paired with $host"
        } else {
            "Pagari Saja — not yet paired."
        }
    }

    private fun requestMediaAccess() {
        if (checkSelfPermission(Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED &&
            checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED
        ) {
            Toast.makeText(this, "Camera and microphone are allowed for parent-requested sessions", Toast.LENGTH_SHORT).show()
        } else {
            requestPermissions(
                arrayOf(Manifest.permission.CAMERA, Manifest.permission.RECORD_AUDIO),
                REQ_MEDIA,
            )
        }
    }

    private fun requestCommsAccess() {        val missing = COMMS_PERMISSIONS.filter { checkSelfPermission(it) != PackageManager.PERMISSION_GRANTED }
        if (missing.isEmpty()) {
            Toast.makeText(this, "Call log, SMS log and contacts are shared", Toast.LENGTH_SHORT).show()
        } else {
            requestPermissions(missing.toTypedArray(), REQ_COMMS)
        }
    }

    /** The call-screening role lets CallGuardService reject calls; Android asks the user to confirm. */
    private fun requestCallScreening() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) {
            Toast.makeText(this, "Call blocking needs Android 10 or later", Toast.LENGTH_LONG).show()
            return
        }
        val roles = getSystemService(RoleManager::class.java)
        when {
            !roles.isRoleAvailable(RoleManager.ROLE_CALL_SCREENING) ->
                Toast.makeText(this, "This phone doesn't support call screening apps", Toast.LENGTH_LONG).show()
            roles.isRoleHeld(RoleManager.ROLE_CALL_SCREENING) ->
                Toast.makeText(this, "Call rules are active", Toast.LENGTH_SHORT).show()
            else -> startActivityForResult(roles.createRequestRoleIntent(RoleManager.ROLE_CALL_SCREENING), REQ_CALL_SCREENING)
        }
    }

    /** SOS reaches the dashboard over the sync channel; SMS is the fallback. */
    private fun sendSos() {
        if (checkSelfPermission(Manifest.permission.SEND_SMS) != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(arrayOf(Manifest.permission.SEND_SMS), REQ_SMS)
            return
        }
        val queued = SosSender.press(this)
        Toast.makeText(
            this,
            if (queued) "SOS queued for the parent" else "SOS already sent; wait a minute",
            Toast.LENGTH_SHORT,
        ).show()
    }

    /** Asks for the one-time VPN consent, then starts the filter service. */
    private fun requestWebFilter() {
        val consent = VpnService.prepare(this)
        if (consent == null) {
            WebFilterService.start(this)
        } else {
            startActivityForResult(consent, REQ_VPN)
        }
    }

    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        if (requestCode == REQ_VPN && resultCode == RESULT_OK) WebFilterService.start(this)
    }

    /** Foreground location first; Android only offers "all the time" as a second step. */
    private fun requestLocationAccess() {
        val fine = Manifest.permission.ACCESS_FINE_LOCATION
        val background = Manifest.permission.ACCESS_BACKGROUND_LOCATION
        when {
            checkSelfPermission(fine) != PackageManager.PERMISSION_GRANTED ->
                requestPermissions(arrayOf(fine, Manifest.permission.ACCESS_COARSE_LOCATION), REQ_LOCATION)
            Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q &&
                checkSelfPermission(background) != PackageManager.PERMISSION_GRANTED ->
                // On Android 11+ this opens the app's location settings page.
                requestPermissions(arrayOf(background), REQ_LOCATION)
            else -> Toast.makeText(this, "Location is allowed all the time", Toast.LENGTH_SHORT).show()
        }
    }

    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<out String>, grantResults: IntArray) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        // Once foreground location is granted, go straight on to "all the time".
        val allGranted = grantResults.isNotEmpty() && grantResults.all { it == PackageManager.PERMISSION_GRANTED }
        if (requestCode == REQ_LOCATION && allGranted) requestLocationAccess()
        if (requestCode == REQ_SMS && allGranted) sendSos()
        if (requestCode == REQ_NOTICE && allGranted) SyncForegroundService.showNotice(this)
    }
}
