package org.sid.browser

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.AtomicFile
import java.io.File
import java.io.FileNotFoundException
import java.io.IOException
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/** The Rust account session is opaque here. Android Keystore owns the non-exportable wrapping key. */
internal class AccountSecrets(context: Context) {
    private val file = AtomicFile(File(context.noBackupFilesDir, "account.session"))

    fun read(): ByteArray? = synchronized(lock) {
        val input = try {
            file.openRead()
        } catch (_: FileNotFoundException) {
            return@synchronized null
        }
        val data = input.use { stream ->
            if (stream.channel.size() > MAX_SESSION_BYTES) throw IOException("Account session is too large")
            stream.readBytes()
        }
        if (data.size < HEADER_BYTES + TAG_BYTES || data[0] != VERSION) {
            throw IOException("Account session has an invalid format")
        }
        val key = keyStore().getKey(KEY_ALIAS, null) as? SecretKey
            ?: throw IOException("Account key is unavailable")
        val cipher = Cipher.getInstance(TRANSFORMATION)
        cipher.init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(TAG_BYTES * 8, data, 1, NONCE_BYTES))
        cipher.updateAAD(AAD)
        cipher.doFinal(data, HEADER_BYTES, data.size - HEADER_BYTES)
    }

    fun write(session: ByteArray) = synchronized(lock) {
        require(session.size <= MAX_SESSION_BYTES - HEADER_BYTES - TAG_BYTES)
        val keys = keyStore()
        val key = keys.getKey(KEY_ALIAS, null) as? SecretKey ?: createKey()
        val cipher = Cipher.getInstance(TRANSFORMATION)
        cipher.init(Cipher.ENCRYPT_MODE, key)
        cipher.updateAAD(AAD)
        check(cipher.iv.size == NONCE_BYTES)
        val ciphertext = cipher.doFinal(session)
        val output = file.startWrite()
        try {
            output.write(VERSION.toInt())
            output.write(cipher.iv)
            output.write(ciphertext)
            file.finishWrite(output)
        } catch (error: Exception) {
            file.failWrite(output)
            throw error
        }
    }

    fun clear() = synchronized(lock) {
        keyStore().deleteEntry(KEY_ALIAS)
        file.delete()
    }

    private fun keyStore(): KeyStore = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }

    private fun createKey(): SecretKey = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore").run {
        init(
            KeyGenParameterSpec.Builder(KEY_ALIAS, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .build(),
        )
        generateKey()
    }

    private companion object {
        val lock = Any()
        const val KEY_ALIAS = "org.sid.browser.account-v1"
        const val TRANSFORMATION = "AES/GCM/NoPadding"
        const val VERSION: Byte = 1
        const val NONCE_BYTES = 12
        const val TAG_BYTES = 16
        const val HEADER_BYTES = 1 + NONCE_BYTES
        const val MAX_SESSION_BYTES = 64 * 1024
        val AAD = KEY_ALIAS.toByteArray(Charsets.UTF_8)
    }
}
