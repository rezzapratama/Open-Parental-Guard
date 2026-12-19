package org.openparentalguard.agent.detect

import java.security.MessageDigest

/**
 * Provenance check before a model asset is loaded. The dashboard records the
 * model name, version and SHA-256; a file that does not match is not loaded.
 */
object ModelAsset {
    private const val HEX = "0123456789abcdef"
    private const val SHA256_HEX_LEN = 64

    fun sha256Hex(bytes: ByteArray): String {
        val digest = MessageDigest.getInstance("SHA-256").digest(bytes)
        val out = StringBuilder(digest.size * 2)
        for (b in digest) {
            val v = b.toInt() and 0xff
            out.append(HEX[v ushr 4]).append(HEX[v and 0x0f])
        }
        return out.toString()
    }

    /** True only when the hash is a lowercase SHA-256 and it matches. */
    fun matches(bytes: ByteArray, expectedSha256: String): Boolean {
        if (expectedSha256.length != SHA256_HEX_LEN) return false
        if (!expectedSha256.all { it in '0'..'9' || it in 'a'..'f' }) return false
        return sha256Hex(bytes) == expectedSha256
    }
}
