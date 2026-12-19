package org.openparentalguard.agent.pairing

import org.json.JSONException
import org.json.JSONObject

/**
 * Wire format for the /pair exchange with desktop-dashboard. Pure — no Android
 * framework dependencies — so it is covered by JVM unit tests (ProtocolTest).
 * Replaces the earlier hand-rolled string building + regex parsing, which did
 * not escape control characters and broke on any whitespace or field reorder.
 */
object PairingProtocol {
    fun requestBody(code: String, deviceName: String): String =
        JSONObject().put("code", code).put("device_name", deviceName).toString()

    /**
     * The cert a new pairing must present, or null to trust the first one seen.
     * A paired phone pairs again only with the dashboard it already pins (the same
     * one at a new address), so a second dashboard (the child's own copy) can't take
     * over and then release it. A pairing without a pin predates TLS and can't sync,
     * so the parent's only way back is a fresh pairing; such a phone in Device Owner
     * mode should be re-provisioned, as nothing tells the two dashboards apart.
     */
    fun pinForPairing(token: String?, certPin: String?): String? = if (token != null) certPin else null

    fun parseResponse(json: String): PairingResult = try {
        val obj = JSONObject(json)
        val token = if (obj.isNull("token")) null else obj.optString("token").ifEmpty { null }
        val status = obj.optString("status").ifEmpty { "error" }
        val releaseCode = if (obj.isNull("release_code")) null else obj.optString("release_code").ifEmpty { null }
        val remoteHost = if (obj.isNull("remote_host")) null else obj.optString("remote_host").ifEmpty { null }
        val remoteAuthKey = if (obj.isNull("remote_authkey")) null else obj.optString("remote_authkey").ifEmpty { null }
        PairingResult(status == "paired" && token != null, token, status, releaseCode, remoteHost = remoteHost, remoteAuthKey = remoteAuthKey)
    } catch (e: JSONException) {
        PairingResult(false, null, "error")
    }
}
