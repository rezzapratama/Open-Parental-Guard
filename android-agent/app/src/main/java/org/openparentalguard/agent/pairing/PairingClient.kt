package org.openparentalguard.agent.pairing

import android.os.Handler
import android.os.Looper
import java.io.OutputStreamWriter
import java.net.HttpURLConnection
import java.net.URL

/**
 * [releaseCode]: the secret that lets this dashboard, and only it, end the Device Owner tier (DeviceOwnerTier).
 * [remoteHost] and [remoteAuthKey]: the optional tailnet path, when the parent configured one.
 */
data class PairingResult(
    val success: Boolean,
    val token: String?,
    val message: String,
    val releaseCode: String? = null,
    val certPin: String? = null,
    val remoteHost: String? = null,
    val remoteAuthKey: String? = null,
)

/**
 * Talks to desktop-dashboard's pairing HTTP server over the LAN.
 * No JSON library: the request/response shape is two fixed fields.
 */
object PairingClient {
    private val mainHandler = Handler(Looper.getMainLooper())

    /** [requiredPin]: the cert the dashboard must present (PairingProtocol.pinForPairing), null on first pairing. */
    fun pair(host: String, port: String, code: String, deviceName: String, requiredPin: String?, callback: (PairingResult) -> Unit) {
        Thread {
            val result = try {
                doPair(host, port.toInt(), code, deviceName, requiredPin)
            } catch (e: javax.net.ssl.SSLHandshakeException) {
                if (requiredPin == null) PairingResult(false, null, e.message ?: "secure connection failed")
                else PairingResult(false, null, "this phone is paired with another dashboard. Unpair it there first")
            } catch (e: Exception) {
                PairingResult(false, null, e.message ?: "connection failed")
            }
            mainHandler.post { callback(result) }
        }.start()
    }

    private fun doPair(host: String, port: Int, code: String, deviceName: String, requiredPin: String?): PairingResult {
        val url = URL("https://$host:$port/pair")
        val conn = url.openConnection() as HttpURLConnection
        val captured = StringBuilder()
        TlsPinning.applyPairing(conn, captured, requiredPin)
        conn.requestMethod = "POST"
        conn.doOutput = true
        conn.connectTimeout = 5000
        conn.readTimeout = 5000
        conn.setRequestProperty("Content-Type", "application/json")

        OutputStreamWriter(conn.outputStream).use { it.write(PairingProtocol.requestBody(code, deviceName)) }

        val responseCode = conn.responseCode
        val stream = if (responseCode in 200..299) conn.inputStream else conn.errorStream
        val response = stream.bufferedReader().use { it.readText() }

        val result = PairingProtocol.parseResponse(response)
        return if (result.success) result.copy(certPin = captured.toString()) else result
    }
}
