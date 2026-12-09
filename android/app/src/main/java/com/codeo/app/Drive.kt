package com.codeo.app

import android.content.Context
import com.google.android.gms.auth.api.identity.AuthorizationRequest
import com.google.android.gms.auth.api.identity.Identity
import com.google.android.gms.common.api.Scope
import com.google.android.gms.tasks.Tasks
import java.io.ByteArrayOutputStream
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder
import java.security.SecureRandom
import javax.crypto.Cipher
import javax.crypto.SecretKeyFactory
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.PBEKeySpec
import javax.crypto.spec.SecretKeySpec
import org.json.JSONObject

/**
 * Backup to the hidden app-data space of the person's Google Drive (only Codeo can see it).
 * The file is encrypted on the phone with a passphrase before it is uploaded; API keys are never included.
 */
object DriveSync {
    private const val SCOPE = "https://www.googleapis.com/auth/drive.appdata"
    private const val FILE = "codeo-backup.bin"
    private const val MAGIC = "CDB1"

    fun request(): AuthorizationRequest = AuthorizationRequest.builder().setRequestedScopes(listOf(Scope(SCOPE))).build()

    // ---- encryption: PBKDF2 -> AES-256-GCM, file = MAGIC + salt(16) + iv(12) + ciphertext
    private fun key(pass: String, salt: ByteArray): SecretKeySpec {
        val f = SecretKeyFactory.getInstance("PBKDF2WithHmacSHA1")
        return SecretKeySpec(f.generateSecret(PBEKeySpec(pass.toCharArray(), salt, 150_000, 256)).encoded, "AES")
    }

    fun encrypt(pass: String, plain: ByteArray): ByteArray {
        val r = SecureRandom()
        val salt = ByteArray(16).also { r.nextBytes(it) }
        val iv = ByteArray(12).also { r.nextBytes(it) }
        val c = Cipher.getInstance("AES/GCM/NoPadding").apply { init(Cipher.ENCRYPT_MODE, key(pass, salt), GCMParameterSpec(128, iv)) }
        return MAGIC.toByteArray() + salt + iv + c.doFinal(plain)
    }

    /** Returns the plain bytes, or null when the passphrase is wrong or the file is not a Codeo backup. */
    fun decrypt(pass: String, data: ByteArray): ByteArray? = try {
        if (data.size < 32 || String(data, 0, 4) != MAGIC) null else {
            val salt = data.copyOfRange(4, 20)
            val iv = data.copyOfRange(20, 32)
            Cipher.getInstance("AES/GCM/NoPadding").apply { init(Cipher.DECRYPT_MODE, key(pass, salt), GCMParameterSpec(128, iv)) }.doFinal(data, 32, data.size - 32)
        }
    } catch (e: Exception) {
        null
    }

    /** Blocking. Returns an access token, or null with [err] set (the person must connect Drive first). */
    private fun token(ctx: Context): Pair<String?, String> = try {
        val res = Tasks.await(Identity.getAuthorizationClient(ctx).authorize(request()))
        if (res.hasResolution()) null to "Connect Google Drive again in Settings > Account." else res.accessToken to ""
    } catch (e: Exception) {
        null to "Google Drive is not available: " + (e.message ?: e.javaClass.simpleName).take(120)
    }

    private fun call(method: String, url: String, token: String, body: ByteArray? = null, contentType: String? = null): Pair<Int, ByteArray> {
        val c = (URL(url).openConnection() as HttpURLConnection).apply {
            requestMethod = if (method == "PATCH") "POST" else method
            if (method == "PATCH") setRequestProperty("X-HTTP-Method-Override", "PATCH")
            connectTimeout = 15000
            readTimeout = 60000
            setRequestProperty("Authorization", "Bearer $token")
            if (body != null) { doOutput = true; setRequestProperty("Content-Type", contentType ?: "application/octet-stream") }
        }
        if (body != null) c.outputStream.use { it.write(body) }
        val code = c.responseCode
        val stream = if (code in 200..299) c.inputStream else c.errorStream
        return code to (stream?.use { s -> ByteArrayOutputStream().also { s.copyTo(it) }.toByteArray() } ?: ByteArray(0))
    }

    private fun findId(token: String): String? {
        val q = URLEncoder.encode("name='$FILE'", "UTF-8")
        val (code, body) = call("GET", "https://www.googleapis.com/drive/v3/files?spaces=appDataFolder&q=$q&fields=files(id,modifiedTime)", token)
        if (code !in 200..299) return null
        val a = JSONObject(String(body)).optJSONArray("files") ?: return null
        return if (a.length() > 0) a.getJSONObject(0).optString("id") else null
    }

    /** Blocking. Returns null when the backup was uploaded, otherwise a message. */
    fun backup(ctx: Context, s: Settings): String? {
        val pass = s.drivePass
        if (pass.isEmpty()) return "Set a backup passphrase first."
        val (tok, err) = token(ctx)
        if (tok == null) return err
        return try {
            val data = encrypt(pass, Exporter.backupJson(ctx, s).toByteArray())
            val id = findId(tok)
            val (code, _) = if (id != null) {
                call("PATCH", "https://www.googleapis.com/upload/drive/v3/files/$id?uploadType=media", tok, data)
            } else {
                val boundary = "codeo" + System.nanoTime()
                val meta = JSONObject().put("name", FILE).put("parents", org.json.JSONArray().put("appDataFolder")).toString()
                val head = "--$boundary\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n$meta\r\n--$boundary\r\nContent-Type: application/octet-stream\r\n\r\n"
                val tail = "\r\n--$boundary--"
                call("POST", "https://www.googleapis.com/upload/drive/v3/files?uploadType=multipart", tok, head.toByteArray() + data + tail.toByteArray(), "multipart/related; boundary=$boundary")
            }
            if (code in 200..299) { s.lastDriveBackup = System.currentTimeMillis(); null } else "Drive refused the upload (HTTP $code)."
        } catch (e: Exception) {
            "Backup failed: " + (e.message ?: e.javaClass.simpleName).take(120)
        }
    }

    /** Blocking. Returns the number of chats restored, or a negative code: -1 failed, -2 nothing in Drive, -3 wrong passphrase. */
    fun restore(ctx: Context, s: Settings): Int {
        val pass = s.drivePass
        if (pass.isEmpty()) return -3
        val (tok, _) = token(ctx)
        if (tok == null) return -1
        return try {
            val id = findId(tok) ?: return -2
            val (code, body) = call("GET", "https://www.googleapis.com/drive/v3/files/$id?alt=media", tok)
            if (code !in 200..299) return -1
            val plain = decrypt(pass, body) ?: return -3
            Exporter.restoreJson(ctx, s, String(plain))
        } catch (e: Exception) {
            -1
        }
    }
}
