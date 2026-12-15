package org.openparentalguard.agent.sync

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyPermanentlyInvalidatedException
import android.security.keystore.KeyProperties
import android.util.Base64
import java.io.File
import java.security.KeyStore
import java.security.SecureRandom
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * The 32-byte key that seals the local database. Android Keystore holds a
 * non-exportable AES key that wraps it; only the wrapped blob is in prefs.
 * A lost Keystore key means the database is discarded: it is a cache of
 * rules the dashboard can send again.
 */
object StorageKey {
    private const val PREFS = "storage_key"
    private const val WRAPPED = "wrapped"
    private const val ALIAS = "opg-storage-key-v1"
    private const val KEYSTORE = "AndroidKeyStore"
    private const val IV_BYTES = 12
    private const val TAG_BITS = 128

    fun databasePath(context: Context): File = File(context.noBackupFilesDir, "opg/state.db")

    fun loadOrCreate(context: Context): ByteArray {
        val prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        prefs.getString(WRAPPED, null)?.let { saved ->
            try {
                return unwrap(Base64.decode(saved, Base64.NO_WRAP))
            } catch (e: KeyPermanentlyInvalidatedException) {
                // The Keystore key is gone (e.g. after a lockscreen reset). Start over.
                // Other failures keep the database: it may still open later.
                databasePath(context).parentFile?.deleteRecursively()
                prefs.edit().remove(WRAPPED).commit()
            }
        }
        val key = ByteArray(32).also { SecureRandom().nextBytes(it) }
        prefs.edit()
            .putString(WRAPPED, Base64.encodeToString(wrap(key), Base64.NO_WRAP))
            .commit()
        return key
    }

    /** Drops the wrapped key and the database it opened. */
    fun clear(context: Context) {
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().clear().commit()
        databasePath(context).parentFile?.deleteRecursively()
    }

    private fun secretKey(): SecretKey {
        val keystore = KeyStore.getInstance(KEYSTORE).apply { load(null) }
        (keystore.getEntry(ALIAS, null) as? KeyStore.SecretKeyEntry)?.let { return it.secretKey }
        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, KEYSTORE)
        generator.init(
            KeyGenParameterSpec.Builder(
                ALIAS,
                KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT,
            )
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .build(),
        )
        return generator.generateKey()
    }

    private fun wrap(key: ByteArray): ByteArray {
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, secretKey())
        return cipher.iv + cipher.doFinal(key)
    }

    private fun unwrap(blob: ByteArray): ByteArray {
        require(blob.size > IV_BYTES) { "wrapped key too short" }
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.DECRYPT_MODE, secretKey(), GCMParameterSpec(TAG_BITS, blob, 0, IV_BYTES))
        return cipher.doFinal(blob, IV_BYTES, blob.size - IV_BYTES)
    }
}
