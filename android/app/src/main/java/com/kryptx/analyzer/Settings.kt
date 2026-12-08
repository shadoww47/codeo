package com.kryptx.analyzer

import android.content.Context
import android.content.SharedPreferences

/** Provider presets: endpoint and default model (same as the desktop app). */
object Providers {
    val names = listOf("nvidia", "groq", "openrouter", "openai", "apinex", "ollama", "lmstudio", "llamacpp")
    val local = setOf("ollama", "lmstudio", "llamacpp")

    fun preset(provider: String): Pair<String, String> = when (provider) {
        "nvidia" -> "https://integrate.api.nvidia.com/v1/chat/completions" to "meta/llama-3.3-70b-instruct"
        "groq" -> "https://api.groq.com/openai/v1/chat/completions" to "llama-3.3-70b-versatile"
        "openrouter" -> "https://openrouter.ai/api/v1/chat/completions" to "meta-llama/llama-3.3-70b-instruct"
        "openai" -> "https://api.openai.com/v1/chat/completions" to "gpt-4o-mini"
        "apinex" -> "https://apinex.bond/v1/chat/completions" to "gpt-4o-mini"
        "ollama" -> "http://127.0.0.1:11434/v1/chat/completions" to "llama3.2"
        "lmstudio" -> "http://127.0.0.1:1234/v1/chat/completions" to "local-model"
        "llamacpp" -> "http://127.0.0.1:8080/v1/chat/completions" to "local"
        else -> "http://127.0.0.1:11434/v1/chat/completions" to "llama3"
    }
}

/** Permission modes: ask before every action, auto-run inside the work folder, or no limits. */
enum class Perm(val id: String, val label: String) {
    ASK("ask", "Ask before every action"),
    AUTO("auto", "Auto-run inside the work folder"),
    YOLO("yolo", "YOLO: no questions, commands anywhere");

    fun next(): Perm = entries[(ordinal + 1) % entries.size]

    companion object {
        fun of(id: String?): Perm = entries.firstOrNull { it.id == id } ?: ASK
    }
}

/** The four ways to use the app. */
enum class Mode(val id: String, val label: String) {
    CHAT("chat", "Chat"), CODE("code", "Code"), TERMINAL("terminal", "Terminal"), BUILD("build", "Build");

    companion object {
        fun of(id: String?): Mode = entries.firstOrNull { it.id == id } ?: CHAT
    }
}

class Settings(context: Context) {
    private val p: SharedPreferences = context.getSharedPreferences("kryptx", Context.MODE_PRIVATE)

    var provider: String
        get() = p.getString("provider", "nvidia") ?: "nvidia"
        set(v) = p.edit().putString("provider", v).apply()
    var endpoint: String
        get() = p.getString("endpoint", null) ?: Providers.preset(provider).first
        set(v) = p.edit().putString("endpoint", v).apply()
    var model: String
        get() = p.getString("model", null) ?: Providers.preset(provider).second
        set(v) = p.edit().putString("model", v).apply()
    /** Stored encrypted with the Android Keystore; an older plain value is encrypted the first time it is read. */
    var apiKey: String
        get() {
            val raw = p.getString("apiKey", "") ?: ""
            if (raw.isNotEmpty() && !Crypto.isEncrypted(raw)) p.edit().putString("apiKey", Crypto.enc(raw)).apply()
            return Crypto.dec(raw)
        }
        set(v) = p.edit().putString("apiKey", if (v.isEmpty()) "" else Crypto.enc(v)).apply()
    var lockMode: String
        get() = p.getString("lockMode", "off") ?: "off"
        set(v) = p.edit().putString("lockMode", v).apply()
    /** Seconds in the background before the app locks again (0 = at once). */
    var lockAfter: Int
        get() = p.getInt("lockAfter", 60)
        set(v) = p.edit().putInt("lockAfter", v).apply()
    var pinHash: String
        get() = p.getString("pinHash", "") ?: ""
        set(v) = p.edit().putString("pinHash", v).apply()
    var pinSalt: String
        get() = p.getString("pinSalt", "") ?: ""
        set(v) = p.edit().putString("pinSalt", v).apply()
    var secure: Boolean
        get() = p.getBoolean("secure", false)
        set(v) = p.edit().putBoolean("secure", v).apply()
    var privacy: Boolean
        get() = p.getBoolean("privacy", false)
        set(v) = p.edit().putBoolean("privacy", v).apply()
    var confirmFiles: Boolean
        get() = p.getBoolean("confirmFiles", true)
        set(v) = p.edit().putBoolean("confirmFiles", v).apply()
    var scanSecrets: Boolean
        get() = p.getBoolean("scanSecrets", true)
        set(v) = p.edit().putBoolean("scanSecrets", v).apply()
    var sigHash: String
        get() = p.getString("sigHash", "") ?: ""
        set(v) = p.edit().putString("sigHash", v).apply()
    var perm: Perm
        get() = Perm.of(p.getString("perm", "ask"))
        set(v) = p.edit().putString("perm", v.id).apply()
    var thinking: Boolean
        get() = p.getBoolean("thinking", true)
        set(v) = p.edit().putBoolean("thinking", v).apply()
    var welcomed: Boolean
        get() = p.getBoolean("welcomed", false)
        set(v) = p.edit().putBoolean("welcomed", v).apply()
    var maxSteps: Int
        get() = p.getInt("maxSteps", 20)
        set(v) = p.edit().putInt("maxSteps", v.coerceIn(4, 60)).apply()

    var theme: String
        get() = p.getString("theme", "system") ?: "system"
        set(v) = p.edit().putString("theme", v).apply()
    var accent: String
        get() = p.getString("accent", "Terracotta") ?: "Terracotta"
        set(v) = p.edit().putString("accent", v).apply()
    var fontScale: Float
        get() = p.getFloat("fontScale", 1f)
        set(v) = p.edit().putFloat("fontScale", v).apply()
    var speak: Boolean
        get() = p.getBoolean("speak", false)
        set(v) = p.edit().putBoolean("speak", v).apply()
    var notify: Boolean
        get() = p.getBoolean("notify", false)
        set(v) = p.edit().putBoolean("notify", v).apply()
    var memory: String
        get() = Crypto.dec(p.getString("memory", "") ?: "")
        set(v) = p.edit().putString("memory", if (v.isEmpty()) "" else Crypto.enc(v)).apply()
    var useMemory: Boolean
        get() = p.getBoolean("useMemory", true)
        set(v) = p.edit().putBoolean("useMemory", v).apply()
    var userName: String
        get() = p.getString("userName", "") ?: ""
        set(v) = p.edit().putString("userName", v.trim().take(30)).apply()
    var nameAsked: Boolean
        get() = p.getBoolean("nameAsked", false)
        set(v) = p.edit().putBoolean("nameAsked", v).apply()
    /** "default" or "mono". */
    var fontStyle: String
        get() = p.getString("fontStyle", "default") ?: "default"
        set(v) = p.edit().putString("fontStyle", v).apply()
    var searxUrl: String
        get() = p.getString("searxUrl", "") ?: ""
        set(v) = p.edit().putString("searxUrl", v.trim()).apply()
    var customInstructions: String
        get() = p.getString("customInstructions", "") ?: ""
        set(v) = p.edit().putString("customInstructions", v).apply()
    var serifAnswers: Boolean
        get() = p.getBoolean("serifAnswers", true)
        set(v) = p.edit().putBoolean("serifAnswers", v).apply()
    var style: String
        get() = p.getString("style", "Normal") ?: "Normal"
        set(v) = p.edit().putString("style", v).apply()
    var webSearch: Boolean
        get() = p.getBoolean("webSearch", false)
        set(v) = p.edit().putBoolean("webSearch", v).apply()

    var haptics: Boolean
        get() = p.getBoolean("haptics", true)
        set(v) = p.edit().putBoolean("haptics", v).apply()
    /** "chat", "code" or "last". */
    var defaultTab: String
        get() = p.getString("defaultTab", "chat") ?: "chat"
        set(v) = p.edit().putString("defaultTab", v).apply()
    private fun list(k: String): Set<String> = (p.getString(k, "") ?: "").split("\n").filter { it.isNotBlank() }.toSet()
    private fun putList(k: String, v: Set<String>) = p.edit().putString(k, v.joinToString("\n")).apply()
    var pinnedProjects: Set<String>
        get() = list("pinP")
        set(v) = putList("pinP", v)
    var archivedProjects: Set<String>
        get() = list("arcP")
        set(v) = putList("arcP", v)
    var chatFolders: Set<String>
        get() = list("fldC")
        set(v) = putList("fldC", v)
    var research: Boolean
        get() = p.getBoolean("research", false)
        set(v) = p.edit().putBoolean("research", v).apply()
    var githubToken: String
        get() = p.getString("githubToken", "") ?: ""
        set(v) = p.edit().putString("githubToken", v.trim()).apply()
    var pinnedChats: Set<String>
        get() = list("pinC")
        set(v) = putList("pinC", v)
    var mode: Mode
        get() = Mode.of(p.getString("mode", "chat"))
        set(v) = p.edit().putString("mode", v.id).apply()
    /** Selected project folder for Code, Terminal and Build (absolute path, empty = none). */
    var project: String
        get() = p.getString("project", "") ?: ""
        set(v) = p.edit().putString("project", v).apply()
    var recentProjects: List<String>
        get() = (p.getString("recents", "") ?: "").split("\n").filter { it.isNotBlank() }
        set(v) = p.edit().putString("recents", v.take(12).joinToString("\n")).apply()
    var favModels: Set<String>
        get() = (p.getString("favs", "") ?: "").split("\n").filter { it.isNotBlank() }.toSet()
        set(v) = p.edit().putString("favs", v.joinToString("\n")).apply()

    /** Picking a provider also sets its endpoint and default model. */
    fun chooseProvider(name: String) {
        val (e, m) = Providers.preset(name)
        p.edit().putString("provider", name).putString("endpoint", e).putString("model", m).apply()
    }

    val needsKey: Boolean get() = apiKey.isEmpty() && provider !in Providers.local
}
