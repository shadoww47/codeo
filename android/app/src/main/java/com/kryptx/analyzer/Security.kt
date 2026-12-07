package com.kryptx.analyzer

import android.app.ActivityManager
import android.content.Context
import android.content.pm.ApplicationInfo
import android.content.pm.PackageManager
import android.os.Build
import android.os.SystemClock
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import androidx.biometric.BiometricManager
import androidx.biometric.BiometricPrompt
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.ContextCompat
import androidx.fragment.app.FragmentActivity
import java.io.File
import java.security.KeyStore
import java.security.MessageDigest
import java.security.SecureRandom
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.SecretKeyFactory
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.PBEKeySpec

/** AES-GCM with a key that lives in the Android Keystore (it never leaves the secure hardware or system store). */
object Crypto {
    private const val ALIAS = "codeo_aes"
    private const val PREFIX = "enc1:"

    private fun key(): SecretKey {
        val ks = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (ks.getKey(ALIAS, null) as? SecretKey)?.let { return it }
        val g = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        g.init(
            KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .build(),
        )
        return g.generateKey()
    }

    /** Encrypts; if the Keystore is unusable the text is returned unchanged so nothing is lost. */
    fun enc(s: String): String = try {
        val c = Cipher.getInstance("AES/GCM/NoPadding")
        c.init(Cipher.ENCRYPT_MODE, key())
        PREFIX + Base64.encodeToString(c.iv + c.doFinal(s.toByteArray(Charsets.UTF_8)), Base64.NO_WRAP)
    } catch (e: Exception) {
        s
    }

    /** Decrypts text made by [enc]; plain text (older data) passes through. Returns "" if the key is gone. */
    fun dec(s: String): String {
        if (!s.startsWith(PREFIX)) return s
        return try {
            val b = Base64.decode(s.substring(PREFIX.length), Base64.NO_WRAP)
            val c = Cipher.getInstance("AES/GCM/NoPadding")
            c.init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(128, b, 0, 12))
            String(c.doFinal(b, 12, b.size - 12), Charsets.UTF_8)
        } catch (e: Exception) {
            ""
        }
    }

    fun isEncrypted(s: String) = s.startsWith(PREFIX)

    fun deleteKey() {
        try {
            KeyStore.getInstance("AndroidKeyStore").apply { load(null) }.deleteEntry(ALIAS)
        } catch (e: Exception) {
        }
    }
}

/** The Codeo PIN: stored only as a salted, slow hash. */
object Pin {
    private fun hash(pin: String, salt: ByteArray): String {
        val f = SecretKeyFactory.getInstance("PBKDF2WithHmacSHA256")
        return Base64.encodeToString(f.generateSecret(PBEKeySpec(pin.toCharArray(), salt, 60_000, 256)).encoded, Base64.NO_WRAP)
    }

    fun set(s: Settings, pin: String) {
        val salt = ByteArray(16).also { SecureRandom().nextBytes(it) }
        s.pinSalt = Base64.encodeToString(salt, Base64.NO_WRAP)
        s.pinHash = hash(pin, salt)
    }

    fun check(s: Settings, pin: String): Boolean {
        if (s.pinHash.isEmpty()) return false
        val salt = Base64.decode(s.pinSalt, Base64.NO_WRAP)
        return MessageDigest.isEqual(hash(pin, salt).toByteArray(), s.pinHash.toByteArray())
    }
}

/** Looks for keys and passwords in text that is about to leave the phone. Reports kinds only, never the secret itself. */
object Secrets {
    private val rules = listOf(
        "an OpenAI/Anthropic-style key (sk-...)" to Regex("""\bsk-[A-Za-z0-9_-]{20,}"""),
        "an NVIDIA key (nvapi-...)" to Regex("""\bnvapi-[A-Za-z0-9_-]{20,}"""),
        "a Groq key (gsk_...)" to Regex("""\bgsk_[A-Za-z0-9]{20,}"""),
        "a Google API key" to Regex("""\bAIza[0-9A-Za-z_-]{35}"""),
        "a GitHub token" to Regex("""\bgh[pousr]_[A-Za-z0-9]{30,}"""),
        "an AWS access key" to Regex("""\bAKIA[0-9A-Z]{16}\b"""),
        "a Slack token" to Regex("""\bxox[baprs]-[A-Za-z0-9-]{10,}"""),
        "a private key block" to Regex("""-----BEGIN [A-Z ]*PRIVATE KEY-----"""),
        "a JSON web token" to Regex("""\beyJ[A-Za-z0-9_-]{10,}\.eyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}"""),
        "a password or token assignment" to Regex("""(?i)\b(password|passwd|secret|api[_-]?key|access[_-]?token)\b\s*[:=]\s*['"]?[^\s'"]{8,}"""),
    )

    fun scan(text: String): List<String> = rules.filter { it.second.containsMatchIn(text) }.map { it.first }

    /** Reads up to 200 KB of a file if it looks like text and scans it. */
    fun scanFile(f: File): List<String> = try {
        val head = f.inputStream().use { st -> val b = ByteArray(200_000); b.copyOf(maxOf(st.read(b), 0)) }
        if (head.take(2000).any { it.toInt() == 0 }) emptyList() else scan(String(head, Charsets.UTF_8))
    } catch (e: Exception) {
        emptyList()
    }
}

/** Checks of the app itself and of the phone. The results are warnings, not proof. */
object Tamper {
    fun fingerprint(ctx: Context): String = try {
        val pm = ctx.packageManager
        val sigs = if (Build.VERSION.SDK_INT >= 28) {
            val info = pm.getPackageInfo(ctx.packageName, PackageManager.GET_SIGNING_CERTIFICATES)
            info.signingInfo?.apkContentsSigners
        } else {
            @Suppress("DEPRECATION")
            pm.getPackageInfo(ctx.packageName, PackageManager.GET_SIGNATURES).signatures
        }
        val bytes = sigs?.firstOrNull()?.toByteArray() ?: ByteArray(0)
        MessageDigest.getInstance("SHA-256").digest(bytes).joinToString(":") { "%02X".format(it) }
    } catch (e: Exception) {
        ""
    }

    fun installer(ctx: Context): String = try {
        if (Build.VERSION.SDK_INT >= 30) ctx.packageManager.getInstallSourceInfo(ctx.packageName).installingPackageName ?: "unknown (sideloaded)"
        else @Suppress("DEPRECATION") (ctx.packageManager.getInstallerPackageName(ctx.packageName) ?: "unknown (sideloaded)")
    } catch (e: Exception) {
        "unknown"
    }

    fun rooted(): Boolean {
        val dirs = System.getenv("PATH")?.split(':').orEmpty() + listOf("/system/bin", "/system/xbin", "/sbin", "/su/bin", "/magisk")
        return Build.TAGS?.contains("test-keys") == true || dirs.any { File(it, "su").exists() }
    }

    /** Warnings to show, using the first-seen signature as the reference. */
    fun warnings(ctx: Context, s: Settings): List<String> {
        val out = mutableListOf<String>()
        if (ctx.applicationInfo.flags and ApplicationInfo.FLAG_DEBUGGABLE != 0) out += "This build is debuggable, so other tools can inspect it. Install the release build."
        val fp = fingerprint(ctx)
        if (fp.isNotEmpty()) {
            if (s.sigHash.isEmpty()) s.sigHash = fp
            if (BuildConfig.EXPECTED_SIG.isNotEmpty() && !fp.replace(":", "").equals(BuildConfig.EXPECTED_SIG, ignoreCase = true)) out += "This copy is not signed with the official Codeo key. Only use it if you built it yourself."
            else if (s.sigHash != fp) out += "The app's signing certificate changed since you first opened it. Only continue if you installed an update yourself."
        }
        if (rooted()) out += "This phone looks rooted. Other apps with root can read Codeo's data."
        return out
    }
}

object Wipe {
    /** Deletes everything Codeo keeps, then asks Android to clear the app's private data (this closes the app). */
    fun all(ctx: Context, engine: Engine) {
        try { engine.runDir.deleteRecursively() } catch (e: Exception) { }
        Crypto.deleteKey()
        (ctx.getSystemService(Context.ACTIVITY_SERVICE) as ActivityManager).clearApplicationUserData()
    }
}

// ---------------------------------------------------------------------------------------------- unlock

fun canUseBiometric(ctx: Context): Boolean {
    val bm = BiometricManager.from(ctx)
    return bm.canAuthenticate(BiometricManager.Authenticators.BIOMETRIC_WEAK or BiometricManager.Authenticators.DEVICE_CREDENTIAL) == BiometricManager.BIOMETRIC_SUCCESS ||
        bm.canAuthenticate(BiometricManager.Authenticators.DEVICE_CREDENTIAL) == BiometricManager.BIOMETRIC_SUCCESS
}

/** Shows the system fingerprint / face / screen-lock prompt. */
fun promptBiometric(act: FragmentActivity, title: String, onOk: () -> Unit, onFail: (String) -> Unit) {
    val bm = BiometricManager.from(act)
    val auth = if (bm.canAuthenticate(BiometricManager.Authenticators.BIOMETRIC_WEAK or BiometricManager.Authenticators.DEVICE_CREDENTIAL) == BiometricManager.BIOMETRIC_SUCCESS)
        BiometricManager.Authenticators.BIOMETRIC_WEAK or BiometricManager.Authenticators.DEVICE_CREDENTIAL
    else BiometricManager.Authenticators.DEVICE_CREDENTIAL
    if (bm.canAuthenticate(auth) != BiometricManager.BIOMETRIC_SUCCESS) {
        onFail("Set a screen lock (PIN, pattern or fingerprint) in your phone's settings first.")
        return
    }
    val prompt = BiometricPrompt(
        act, ContextCompat.getMainExecutor(act),
        object : BiometricPrompt.AuthenticationCallback() {
            override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) = onOk()
            override fun onAuthenticationError(errorCode: Int, errString: CharSequence) = onFail(errString.toString())
        },
    )
    prompt.authenticate(BiometricPrompt.PromptInfo.Builder().setTitle(title).setAllowedAuthenticators(auth).build())
}

@Composable
fun LockScreen(vm: MainViewModel) {
    val ctx = LocalContext.current
    val act = ctx as? FragmentActivity
    val mode = vm.settings.lockMode
    var pin by remember { mutableStateOf("") }
    var msg by remember { mutableStateOf("") }
    var now by remember { mutableStateOf(SystemClock.elapsedRealtime()) }
    var fails by remember { mutableStateOf(0) }
    var blockedUntil by remember { mutableStateOf(0L) }
    fun tryBio() {
        if (act != null) promptBiometric(act, "Unlock Codeo", { vm.unlock() }, { msg = it })
    }
    LaunchedEffect(Unit) { if (mode == "biometric") tryBio() }
    LaunchedEffect(blockedUntil) {
        while (SystemClock.elapsedRealtime() < blockedUntil) {
            now = SystemClock.elapsedRealtime()
            kotlinx.coroutines.delay(500)
        }
        now = SystemClock.elapsedRealtime()
    }
    val wait = ((blockedUntil - now) / 1000).coerceAtLeast(0)
    Column(Modifier.fillMaxSize().padding(28.dp), verticalArrangement = Arrangement.Center, horizontalAlignment = Alignment.CenterHorizontally) {
        Starburst(52.sp, spinning = true, seconds = 14)
        Text("Codeo is locked", fontFamily = SerifFont, fontWeight = FontWeight.Medium, fontSize = 28.sp, modifier = Modifier.padding(top = 10.dp))
        if (mode == "pin") {
            OutlinedTextField(
                value = pin, onValueChange = { pin = it.filter { c -> c.isDigit() }.take(8) }, singleLine = true,
                label = { Text("PIN") }, visualTransformation = PasswordVisualTransformation(),
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.NumberPassword), modifier = Modifier.fillMaxWidth().padding(top = 22.dp),
            )
            Button(enabled = pin.length >= 4 && wait == 0L, modifier = Modifier.fillMaxWidth().padding(top = 12.dp).height(50.dp), onClick = {
                if (Pin.check(vm.settings, pin)) vm.unlock() else {
                    fails++
                    pin = ""
                    msg = "Wrong PIN."
                    if (fails >= 5) {
                        blockedUntil = SystemClock.elapsedRealtime() + 30_000
                        fails = 0
                    }
                }
            }) { Text(if (wait > 0) "Try again in ${wait}s" else "Unlock") }
        } else {
            Button(modifier = Modifier.fillMaxWidth().padding(top = 22.dp).height(50.dp), onClick = { tryBio() }) { Text("Unlock") }
        }
        if (msg.isNotEmpty()) Text(msg, color = MaterialTheme.colorScheme.error, textAlign = TextAlign.Center, modifier = Modifier.padding(top = 12.dp))
    }
}
