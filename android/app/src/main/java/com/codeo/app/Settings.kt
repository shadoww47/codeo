package com.codeo.app

import android.content.Context
import android.content.SharedPreferences

/** Provider presets: endpoint and default model (same as the desktop app). */
object Providers {
    val names = listOf("nvidia", "groq", "openrouter", "gemini", "openai", "apinex", "ollama", "lmstudio", "llamacpp")
    val local = setOf("ollama", "lmstudio", "llamacpp")

    fun preset(provider: String): Pair<String, String> = when (provider) {
        "nvidia" -> "https://integrate.api.nvidia.com/v1/chat/completions" to "meta/llama-3.3-70b-instruct"
        "groq" -> "https://api.groq.com/openai/v1/chat/completions" to "llama-3.3-70b-versatile"
        "openrouter" -> "https://openrouter.ai/api/v1/chat/completions" to "meta-llama/llama-3.3-70b-instruct"
        "gemini" -> "https://generativelanguage.googleapis.com/v1beta/openai/chat/completions" to "gemini-2.0-flash"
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
    REVIEW("review", "Review file changes (shows the diff), auto-run the rest"),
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
    private val p: SharedPreferences = context.getSharedPreferences("codeo", Context.MODE_PRIVATE)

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
            return KeyKit.clean(Crypto.dec(raw))
        }
        set(v) = p.edit().putString("apiKey", KeyKit.clean(v).let { if (it.isEmpty()) "" else Crypto.enc(it) }).apply()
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
    var dictLang: String
        get() = p.getString("dictLang", "") ?: ""
        set(v) = p.edit().putString("dictLang", v).apply()
    var voiceLang: String
        get() = p.getString("voiceLang", "") ?: ""
        set(v) = p.edit().putString("voiceLang", v).apply()
    /** Reply speech speed: 0.6 to 1.6. */
    /** "python" (default) or "rust": which engine runs code mode. Rust hands unsupported runs to Python itself. */
    var engineKind: String
        get() = p.getString("engineKind", "python") ?: "python"
        set(v) = p.edit().putString("engineKind", if (v == "rust") "rust" else "python").apply()

    var voiceRate: Float
        get() = p.getFloat("voiceRate", 1.0f)
        set(v) = p.edit().putFloat("voiceRate", v.coerceIn(0.6f, 1.6f)).apply()
    var voiceSetupDone: Boolean
        get() = p.getBoolean("voiceSetupDone", false)
        set(v) = p.edit().putBoolean("voiceSetupDone", v).apply()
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
    /** A model chosen for one chat only (same provider); empty = use the default. */
    fun chatModel(id: String): String = p.getString("cm_$id", "") ?: ""
    fun setChatModel(id: String, m: String) = p.edit().apply { if (m.isEmpty()) remove("cm_$id") else putString("cm_$id", m) }.apply()

    /** Battery saver: no press bounce, no spinning mark, no entrance animations. */
    var calmMotion: Boolean
        get() = p.getBoolean("calmMotion", false)
        set(v) = p.edit().putBoolean("calmMotion", v).apply()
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
    var autoUpdate: Boolean
        get() = p.getBoolean("autoUpdate", true)
        set(v) = p.edit().putBoolean("autoUpdate", v).apply()
    var lastUpdateCheck: Long
        get() = p.getLong("lastUpdateCheck", 0L)
        set(v) = p.edit().putLong("lastUpdateCheck", v).apply()
    var lastSeenCode: Long
        get() = p.getLong("lastSeenCode", 0L)
        set(v) = p.edit().putLong("lastSeenCode", v).apply()
    var driveAuto: Boolean
        get() = p.getBoolean("driveAuto", false)
        set(v) = p.edit().putBoolean("driveAuto", v).apply()
    var driveConnected: Boolean
        get() = p.getBoolean("driveConnected", false)
        set(v) = p.edit().putBoolean("driveConnected", v).apply()
    var lastDriveBackup: Long
        get() = p.getLong("lastDriveBackup", 0L)
        set(v) = p.edit().putLong("lastDriveBackup", v).apply()
    /** The Drive backup passphrase, kept encrypted with the Android Keystore. */
    var drivePass: String
        get() = Crypto.dec(p.getString("drivePass", "") ?: "")
        set(v) = p.edit().putString("drivePass", if (v.isEmpty()) "" else Crypto.enc(v)).apply()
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
    /** Stored encrypted with the Android Keystore (an older plain value is encrypted when first read). */
    var githubToken: String
        get() {
            val raw = p.getString("githubToken", "") ?: ""
            if (raw.isNotEmpty() && !Crypto.isEncrypted(raw)) p.edit().putString("githubToken", Crypto.enc(raw)).apply()
            return Crypto.dec(raw).trim()
        }
        set(v) = p.edit().putString("githubToken", v.trim().let { if (it.isEmpty()) "" else Crypto.enc(it) }).apply()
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
    // ---- usage log: "yyyy-MM-dd|model" -> [tokens in, tokens out]
    fun addUsage(model: String, tin: Int, tout: Int) {
        if (tin <= 0 && tout <= 0) return
        val day = java.text.SimpleDateFormat("yyyy-MM-dd", java.util.Locale.US).format(java.util.Date())
        val o = try { org.json.JSONObject(p.getString("usageLog", "{}") ?: "{}") } catch (e: Exception) { org.json.JSONObject() }
        val k = "$day|$model"
        val a = o.optJSONArray(k) ?: org.json.JSONArray().put(0).put(0)
        o.put(k, org.json.JSONArray().put(a.optInt(0) + tin).put(a.optInt(1) + tout))
        // keep about 60 days
        val keys = o.keys().asSequence().toList().sorted()
        if (keys.size > 400) keys.take(keys.size - 400).forEach { o.remove(it) }
        p.edit().putString("usageLog", o.toString()).apply()
    }

    /** (day, model, in, out) rows, newest day first. */
    fun usageRows(): List<List<Any>> {
        val o = try { org.json.JSONObject(p.getString("usageLog", "{}") ?: "{}") } catch (e: Exception) { return emptyList() }
        return o.keys().asSequence().map { k ->
            val a = o.getJSONArray(k)
            listOf<Any>(k.substringBefore('|'), k.substringAfter('|'), a.optInt(0), a.optInt(1))
        }.sortedByDescending { it[0] as String }.toList()
    }

    // ---- My models (named entries with their own endpoint, model and key; the key is stored encrypted)
    private fun profileArray(): org.json.JSONArray = try { org.json.JSONArray(p.getString("profiles", "[]") ?: "[]") } catch (e: Exception) { org.json.JSONArray() }
    private fun putProfiles(list: List<Prof>) {
        val a = org.json.JSONArray()
        list.forEach { o -> a.put(org.json.JSONObject().put("name", o.name).put("provider", o.provider).put("endpoint", o.endpoint).put("model", o.model).put("key", if (o.key.isEmpty()) "" else Crypto.enc(o.key))) }
        p.edit().putString("profiles", a.toString()).apply()
    }

    fun profiles(): List<Prof> {
        val a = profileArray()
        return (0 until a.length()).map { i ->
            val o = a.getJSONObject(i)
            Prof(o.optString("name"), o.optString("provider"), o.optString("endpoint"), o.optString("model"), KeyKit.clean(Crypto.dec(o.optString("key"))))
        }
    }

    fun profileNames(): List<String> = profiles().map { it.name }

    /** The key a model entry should use: its own, or the main key when it has none. */
    fun keyFor(pr: Prof): String = pr.key.ifEmpty { apiKey }

    /** Adds or replaces an entry. Returns false when the limit of [ModelKit.MAX] is reached. */
    fun addProfile(pr: Prof): Boolean {
        val l = profiles().filter { it.name != pr.name }
        if (l.size >= ModelKit.MAX) return false
        putProfiles(l + pr)
        return true
    }

    fun saveProfile(name: String): Boolean {
        val n = name.trim().take(30)
        if (n.isEmpty()) return false
        return addProfile(Prof(n, provider, endpoint, model, apiKey))
    }

    fun useProfile(name: String) {
        profiles().firstOrNull { it.name == name }?.let { o ->
            p.edit().putString("provider", o.provider).putString("endpoint", o.endpoint).putString("model", o.model).apply()
            if (o.key.isNotEmpty()) apiKey = o.key
        }
    }

    fun deleteProfile(name: String) = putProfiles(profiles().filter { it.name != name })

    /** Text shown in the in-app models file editor (keys included, because it is only ever shown inside Codeo). */
    fun modelsJson(): String = profiles().let { if (it.isEmpty()) ModelKit.EXAMPLE else ModelKit.toJson(it) }

    /** Validates and stores the editor text. Returns an error message, or null when saved. */
    fun setModelsJson(text: String): String? {
        val (list, err) = ModelKit.parse(text)
        if (list == null) return err
        putProfiles(list)
        return null
    }

    fun chooseProvider(name: String) {
        val (e, m) = Providers.preset(name)
        p.edit().putString("provider", name).putString("endpoint", e).putString("model", m).apply()
    }

    val needsKey: Boolean get() = apiKey.isEmpty() && provider !in Providers.local
}
