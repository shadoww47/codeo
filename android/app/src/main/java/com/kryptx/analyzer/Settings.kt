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
    var apiKey: String
        get() = p.getString("apiKey", "") ?: ""
        set(v) = p.edit().putString("apiKey", v).apply()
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

    /** Picking a provider also sets its endpoint and default model. */
    fun chooseProvider(name: String) {
        val (e, m) = Providers.preset(name)
        p.edit().putString("provider", name).putString("endpoint", e).putString("model", m).apply()
    }

    val needsKey: Boolean get() = apiKey.isEmpty() && provider !in Providers.local
}
