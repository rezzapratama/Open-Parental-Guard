package org.openparentalguard.agent.pairing

import java.net.HttpURLConnection
import java.security.MessageDigest
import java.security.cert.CertificateException
import java.security.cert.X509Certificate
import javax.net.ssl.HostnameVerifier
import javax.net.ssl.HttpsURLConnection
import javax.net.ssl.SSLContext
import javax.net.ssl.X509TrustManager

/**
 * sec1: the dashboard serves a self-signed cert over the LAN, so we don't use
 * the system trust store. Instead the phone pins the exact cert captured at
 * pairing (trust-on-first-use) and rejects any other on every later call — a
 * passive sniffer sees only ciphertext, and a later active MITM is refused.
 * Residual gap: an active MITM present during the one pairing handshake is
 * trusted-on-first-use (no pin yet). Tailscale (net1) closes that.
 */
object TlsPinning {
    fun hex(bytes: ByteArray): String = bytes.joinToString("") { "%02x".format(it.toInt() and 0xff) }

    fun fingerprint(cert: X509Certificate): String =
        hex(MessageDigest.getInstance("SHA-256").digest(cert.encoded))

    /** TOFU when [expected] is null: used ONLY for the pairing handshake, which must accept the cert to capture it. */
    fun accept(presented: String, expected: String?): Boolean = expected == null || presented == expected

    /**
     * sec1 fail-closed gate for sync: a device may sync only once it has pinned a cert. No pin means
     * "not paired under sec1" (e.g. paired before sec1) — refuse and make the parent re-pair, rather
     * than fall back to accepting any cert forever.
     */
    fun pinnedSyncAllowed(pin: String?): Boolean = !pin.isNullOrEmpty()

    private class Pinning(val expected: String?, val captured: StringBuilder?) : X509TrustManager {
        override fun checkServerTrusted(chain: Array<X509Certificate>?, authType: String?) {
            val leaf = chain?.firstOrNull() ?: throw CertificateException("empty certificate chain")
            val pin = fingerprint(leaf)
            captured?.apply { setLength(0); append(pin) }
            if (!accept(pin, expected)) throw CertificateException("certificate pin mismatch")
        }

        override fun checkClientTrusted(chain: Array<X509Certificate>?, authType: String?) {}
        override fun getAcceptedIssuers(): Array<X509Certificate> = arrayOf()
    }

    /** Pairing only: record the dashboard's cert into [captured]; any cert on first use, else only [required]. */
    fun applyPairing(conn: HttpURLConnection, captured: StringBuilder, required: String?) =
        install(conn, Pinning(required, captured))

    /** Every call after pairing: the cert must match [pin]. Non-null by type — there is no accept-any fallback. */
    fun applyPinned(conn: HttpURLConnection, pin: String) = install(conn, Pinning(pin, null))

    private fun install(conn: HttpURLConnection, trust: X509TrustManager) {
        // Fail closed: a plain-HTTP connection would skip pinning entirely, so refuse it outright.
        if (conn !is HttpsURLConnection) throw IllegalStateException("sec1: refusing a non-HTTPS connection")
        val ctx = SSLContext.getInstance("TLS")
        ctx.init(null, arrayOf(trust), null)
        conn.sslSocketFactory = ctx.socketFactory
        // We verify the cert by pin, not by hostname (the dashboard is reached by raw LAN IP).
        conn.hostnameVerifier = HostnameVerifier { _, _ -> true }
    }
}
