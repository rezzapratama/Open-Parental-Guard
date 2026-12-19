package org.openparentalguard.agent.sync

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Log
import java.io.File
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * Auth key for the remote node, wrapped by an AES key that lives in the
 * Android Keystore, so the key never reaches disk in the clear. It exists only
 * until the first join: node state then authenticates on its own, so
 * [discardKey] keeps the host and drops the key.
 */
object RemoteKeyStore {
    private const val TAG = "RemoteKeyStore"
    private const val KEYSTORE = "AndroidKeyStore"
    private const val ALIAS = "pagari-remote-authkey"
    private const val FILE = "remote-authkey"
    private const val IV_BYTES = 12

    fun save(context: Context, authKey: String): Boolean = try {
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, secretKey())
        val target = file(context)
        target.parentFile?.mkdirs()
        target.writeBytes(cipher.iv + cipher.doFinal(authKey.toByteArray(Charsets.UTF_8)))
        true
    } catch (e: Exception) {
        Log.w(TAG, "could not store the auth key: ${e.message}")
        false
    }

    fun load(context: Context): String? = try {
        val bytes = file(context).takeIf { it.isFile }?.readBytes()
        val key = existingKey()
        if (bytes == null || key == null || bytes.size <= IV_BYTES) {
            null
        } else {
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(128, bytes.copyOfRange(0, IV_BYTES)))
            String(cipher.doFinal(bytes.copyOfRange(IV_BYTES, bytes.size)), Charsets.UTF_8)
        }
    } catch (e: Exception) {
        // A Keystore key can die with a factory reset or a re-enrollment; the
        // parent then has to pair the remote path again.
        Log.w(TAG, "stored auth key unreadable: ${e.message}")
        null
    }

    fun hasKey(context: Context): Boolean = file(context).isFile

    /** After a successful join: node state authenticates without the key. */
    fun discardKey(context: Context) {
        file(context).delete()
    }

    fun clear(context: Context) {
        file(context).delete()
        try {
            KeyStore.getInstance(KEYSTORE).apply { load(null) }.deleteEntry(ALIAS)
        } catch (e: Exception) {
            Log.w(TAG, "could not delete the Keystore key: ${e.message}")
        }
    }

    private fun file(context: Context) = File(context.noBackupFilesDir, FILE)

    private fun existingKey(): SecretKey? {
        val entry = KeyStore.getInstance(KEYSTORE).apply { load(null) }.getEntry(ALIAS, null)
        return (entry as? KeyStore.SecretKeyEntry)?.secretKey
    }

    private fun secretKey(): SecretKey {
        existingKey()?.let { return it }
        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, KEYSTORE)
        generator.init(
            KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .build(),
        )
        return generator.generateKey()
    }
}
