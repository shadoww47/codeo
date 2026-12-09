package com.codeo.app

import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInstaller
import android.net.Uri
import android.os.Build
import android.provider.Settings as AndroidSettings
import androidx.core.content.pm.PackageInfoCompat
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import org.json.JSONObject

/** In-app updates from GitHub releases. The release carries codeo.apk and a small version.json. */
object Updater {
    const val REPO = "shadoww47/codeo"
    const val ACTION = "com.codeo.app.INSTALL_RESULT"

    data class Info(val name: String, val code: Long, val notes: String, val apkUrl: String)

    /** Result of the last install attempt, shown in Settings. */
    @Volatile var lastResult: String = ""

    fun installedCode(ctx: Context): Long = try {
        PackageInfoCompat.getLongVersionCode(ctx.packageManager.getPackageInfo(ctx.packageName, 0))
    } catch (e: Exception) {
        0L
    }

    private fun get(url: String, accept: String = "application/json"): String? = try {
        val c = (URL(url).openConnection() as HttpURLConnection).apply {
            connectTimeout = 10000
            readTimeout = 15000
            setRequestProperty("Accept", accept)
            setRequestProperty("User-Agent", "Codeo-updater")
        }
        if (c.responseCode in 200..299) c.inputStream.bufferedReader().use { it.readText() } else null
    } catch (e: Exception) {
        null
    }

    /** Blocking. Returns the newest release when it is newer than this install, else null. Throws nothing. */
    fun check(ctx: Context): Info? = try {
        val rel = JSONObject(get("https://api.github.com/repos/$REPO/releases/latest") ?: return null)
        val assets = rel.optJSONArray("assets") ?: return null
        var apk = ""
        var ver = ""
        for (i in 0 until assets.length()) {
            val a = assets.getJSONObject(i)
            when (a.optString("name")) {
                "codeo.apk" -> apk = a.optString("browser_download_url")
                "version.json" -> ver = a.optString("browser_download_url")
            }
        }
        if (apk.isEmpty() || ver.isEmpty()) null else {
            val v = JSONObject(get(ver) ?: return null)
            val code = v.optLong("code")
            if (code > installedCode(ctx)) Info(v.optString("name", rel.optString("tag_name")), code, rel.optString("body").take(1500), apk) else null
        }
    } catch (e: Exception) {
        null
    }

    /** Blocking download into the cache. [progress] gets 0..100. */
    fun download(ctx: Context, info: Info, progress: (Int) -> Unit): File? = try {
        val out = File(ctx.cacheDir, "update").apply { mkdirs() }.let { File(it, "codeo-${info.code}.apk") }
        val c = (URL(info.apkUrl).openConnection() as HttpURLConnection).apply {
            connectTimeout = 15000
            readTimeout = 30000
            instanceFollowRedirects = true
        }
        val total = c.contentLengthLong
        c.inputStream.use { i ->
            out.outputStream().use { o ->
                val buf = ByteArray(64 * 1024)
                var done = 0L
                while (true) {
                    val n = i.read(buf)
                    if (n < 0) break
                    o.write(buf, 0, n)
                    done += n
                    if (total > 0) progress((done * 100 / total).toInt())
                }
            }
        }
        if (out.length() > 1_000_000) out else null
    } catch (e: Exception) {
        null
    }

    fun canInstall(ctx: Context) = ctx.packageManager.canRequestPackageInstalls()

    /** Opens the system page where the person allows Codeo to install updates. */
    fun askPermission(ctx: Context) {
        ctx.startActivity(Intent(AndroidSettings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:" + ctx.packageName)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }

    /**
     * Hands the APK to Android's installer. On Android 12 and newer, when Codeo itself installed the
     * current version, Android can apply the update without a prompt; otherwise the system asks once.
     */
    fun install(ctx: Context, apk: File): Boolean = try {
        val pi = ctx.packageManager.packageInstaller
        val params = PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL)
        if (Build.VERSION.SDK_INT >= 31) params.setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_NOT_REQUIRED)
        val id = pi.createSession(params)
        pi.openSession(id).use { s ->
            apk.inputStream().use { i -> s.openWrite("codeo.apk", 0, apk.length()).use { o -> i.copyTo(o); s.fsync(o) } }
            val intent = Intent(ctx, InstallReceiver::class.java).setAction(ACTION)
            val flags = PendingIntent.FLAG_UPDATE_CURRENT or (if (Build.VERSION.SDK_INT >= 31) PendingIntent.FLAG_MUTABLE else 0)
            s.commit(PendingIntent.getBroadcast(ctx, id, intent, flags).intentSender)
        }
        true
    } catch (e: Exception) {
        lastResult = "Could not start the install: " + (e.message ?: e.javaClass.simpleName)
        false
    }
}

/** Receives the installer's answer; shows the system confirmation when Android needs one. */
class InstallReceiver : BroadcastReceiver() {
    override fun onReceive(ctx: Context, intent: Intent) {
        when (intent.getIntExtra(PackageInstaller.EXTRA_STATUS, -1)) {
            PackageInstaller.STATUS_PENDING_USER_ACTION -> {
                @Suppress("DEPRECATION")
                val next = intent.getParcelableExtra<Intent>(Intent.EXTRA_INTENT)
                next?.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)?.let { ctx.startActivity(it) }
            }
            PackageInstaller.STATUS_SUCCESS -> Updater.lastResult = "Updated."
            else -> Updater.lastResult = "Install did not finish: " + (intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE) ?: "unknown reason")
        }
    }
}
