package nl.anwari.fitness.login

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyPermanentlyInvalidatedException
import android.security.keystore.KeyProperties
import android.util.AtomicFile
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.Plugin
import java.io.File
import java.io.FileNotFoundException
import java.io.IOException
import java.security.KeyStore
import javax.crypto.AEADBadTagException
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

private const val KEYSTORE = "AndroidKeyStore"
private const val KEY = "nextcloud-account"
private const val CIPHER = "AES/GCM/NoPadding"
private const val IV_BYTES = 12
private const val TAG_BITS = 128

@InvokeArg
class SaveArgs {
    lateinit var data: String
}

@InvokeArg
class OpenArgs {
    lateinit var url: String
}

@TauriPlugin
class NextcloudLoginPlugin(activity: Activity) : Plugin(activity) {
    private val context = activity.applicationContext
    private val keys = KeyStore.getInstance(KEYSTORE).apply { load(null) }

    // Android leaves this folder out of backups, where the key could not come along.
    private val file = AtomicFile(File(context.noBackupFilesDir, "nextcloud-account"))

    @Command
    fun load(invoke: Invoke) {
        val data = try {
            decrypt(file.readFully())
        } catch (_: FileNotFoundException) {
            null
        } catch (_: AEADBadTagException) {
            null
        } catch (_: KeyPermanentlyInvalidatedException) {
            null
        }
        if (data == null) invoke.resolve() else invoke.resolveObject(data)
    }

    @Command
    fun save(invoke: Invoke) {
        val args = invoke.parseArgs(SaveArgs::class.java)
        val cipher = Cipher.getInstance(CIPHER)
        cipher.init(Cipher.ENCRYPT_MODE, newKey())
        val sealed = cipher.iv + cipher.doFinal(args.data.toByteArray())
        val stream = file.startWrite()
        try {
            stream.write(sealed)
            file.finishWrite(stream)
        } catch (e: IOException) {
            file.failWrite(stream)
            throw e
        }
        // finishWrite only logs it when it fails, and the server gives the password once.
        if (!file.readFully().contentEquals(sealed)) throw IOException("the account was not stored")
        invoke.resolve()
    }

    @Command
    fun clear(invoke: Invoke) {
        file.delete()
        keys.deleteEntry(KEY)
        invoke.resolve()
    }

    @Command
    fun open(invoke: Invoke) {
        val args = invoke.parseArgs(OpenArgs::class.java)
        context.startActivity(
            Intent(Intent.ACTION_VIEW, Uri.parse(args.url))
                .addCategory(Intent.CATEGORY_BROWSABLE)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        )
        invoke.resolve()
    }

    private fun decrypt(sealed: ByteArray): String? {
        if (sealed.size < IV_BYTES + TAG_BITS / 8) return null
        val key = keys.getKey(KEY, null) ?: return null
        val cipher = Cipher.getInstance(CIPHER)
        cipher.init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(TAG_BITS, sealed, 0, IV_BYTES))
        return String(cipher.doFinal(sealed, IV_BYTES, sealed.size - IV_BYTES))
    }

    /** Replaces the old key, so data stored before can never be read again. */
    private fun newKey(): SecretKey =
        KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, KEYSTORE).run {
            init(
                KeyGenParameterSpec.Builder(
                    KEY,
                    KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT
                )
                    .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                    .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                    .setKeySize(256)
                    .build()
            )
            generateKey()
        }
}
