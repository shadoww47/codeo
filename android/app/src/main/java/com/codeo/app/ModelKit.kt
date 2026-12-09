package com.codeo.app

import org.json.JSONArray
import org.json.JSONObject

/** Cleans pasted API keys and recognises which provider a key belongs to. */
object KeyKit {
    /** Removes spaces, line breaks, quotes, a leading "Bearer" or "Authorization:" and invisible characters. */
    fun clean(raw: String): String {
        var k = raw.replace(Regex("[\\u200B-\\u200D\\uFEFF\\s]"), "")
        if (k.startsWith("Authorization:", true)) k = k.substring(14)
        if (k.startsWith("Bearer", true)) k = k.substring(6)
        return k.trim('"', '\'', '`', ',', ';')
    }

    fun detect(key: String): String? = when {
        key.startsWith("nvapi-") -> "nvidia"
        key.startsWith("gsk_") -> "groq"
        key.startsWith("sk-or-") -> "openrouter"
        key.startsWith("AIza") -> "gemini"
        key.startsWith("sk-") -> "openai"
        else -> null
    }

    fun providerOf(endpoint: String): String? = when {
        "nvidia.com" in endpoint -> "nvidia"
        "groq.com" in endpoint -> "groq"
        "openrouter.ai" in endpoint -> "openrouter"
        "openai.com" in endpoint -> "openai"
        "generativelanguage.googleapis.com" in endpoint -> "gemini"
        else -> null
    }

    /** Text to add to a 401/403 error when the key obviously belongs to a different provider. */
    fun mismatch(endpoint: String, key: String): String {
        val kp = detect(clean(key)) ?: return ""
        val ep = providerOf(endpoint) ?: return ""
        return if (kp != ep) "\n\nThis key looks like a $kp key, but the endpoint is $ep. Open Settings > Model, or paste the key again so Codeo switches provider for you." else ""
    }
}

/** One model entry in "My models": its own endpoint, model name and (optional) key. A blank key uses the main key. */
data class Prof(val name: String, val provider: String, val endpoint: String, val model: String, val key: String)

object ModelKit {
    const val MAX = 5

    /** Ready-made entries that have a free tier at the provider (names and limits can change; check the provider). */
    val FREE = listOf(
        Prof("Llama 3.3 70B (NVIDIA)", "nvidia", Providers.preset("nvidia").first, "meta/llama-3.3-70b-instruct", ""),
        Prof("Nemotron 70B (NVIDIA)", "nvidia", Providers.preset("nvidia").first, "nvidia/llama-3.1-nemotron-70b-instruct", ""),
        Prof("Llama 3.3 70B (Groq)", "groq", Providers.preset("groq").first, "llama-3.3-70b-versatile", ""),
        Prof("Llama 3.1 8B fast (Groq)", "groq", Providers.preset("groq").first, "llama-3.1-8b-instant", ""),
        Prof("Llama 3.3 70B free (OpenRouter)", "openrouter", Providers.preset("openrouter").first, "meta-llama/llama-3.3-70b-instruct:free", ""),
        Prof("DeepSeek R1 free (OpenRouter)", "openrouter", Providers.preset("openrouter").first, "deepseek/deepseek-r1:free", ""),
        Prof("Gemini 2.0 Flash (Google)", "gemini", Providers.preset("gemini").first, "gemini-2.0-flash", ""),
    )

    /** From a provider's model list, keep the ones that cost nothing to try. OpenRouter marks them ":free". */
    fun freeOnly(provider: String, ids: List<String>): List<String> = when (provider) {
        "openrouter" -> ids.filter { it.endsWith(":free") }
        "nvidia" -> ids.filter { id -> listOf("llama", "nemotron", "mistral", "gemma", "qwen", "phi", "deepseek").any { it in id.lowercase() } && "embed" !in id && "rerank" !in id }
        "gemini" -> ids.map { it.removePrefix("models/") }.filter { "gemini" in it && "embed" !in it }
        else -> ids.filter { "embed" !in it && "whisper" !in it && "guard" !in it && "tts" !in it }
    }.take(14)

    fun toJson(list: List<Prof>, withKeys: Boolean = true): String {
        val a = JSONArray()
        list.forEach { p -> a.put(JSONObject().put("name", p.name).put("endpoint", p.endpoint).put("model", p.model).put("key", if (withKeys) p.key else "")) }
        return JSONObject().put("models", a).toString(2)
    }

    val EXAMPLE: String = toJson(
        listOf(
            Prof("Llama 70B (NVIDIA)", "nvidia", Providers.preset("nvidia").first, "meta/llama-3.3-70b-instruct", "nvapi-PASTE-YOUR-KEY"),
            Prof("Llama 70B (Groq)", "groq", Providers.preset("groq").first, "llama-3.3-70b-versatile", "gsk_PASTE-YOUR-KEY"),
            Prof("Free Llama (OpenRouter)", "openrouter", Providers.preset("openrouter").first, "meta-llama/llama-3.3-70b-instruct:free", "sk-or-PASTE-YOUR-KEY"),
        ),
    )

    /** Parses the editor text. Returns the entries, or an error message. */
    fun parse(text: String): Pair<List<Prof>?, String> {
        val arr = try {
            val t = text.trim()
            if (t.startsWith("[")) JSONArray(t) else JSONObject(t).getJSONArray("models")
        } catch (e: Exception) {
            return null to "This is not valid JSON: " + (e.message ?: "check commas and quotes").take(80)
        }
        if (arr.length() > MAX) return null to "You can keep at most $MAX models."
        val out = ArrayList<Prof>()
        for (i in 0 until arr.length()) {
            val o = arr.optJSONObject(i) ?: return null to "Entry ${i + 1} is not an object."
            val key = KeyKit.clean(o.optString("key")).let { if ("PASTE" in it) "" else it }
            val model = o.optString("model").trim()
            if (model.isEmpty()) return null to "Entry ${i + 1} needs a \"model\"."
            var endpoint = o.optString("endpoint").trim()
            var provider = o.optString("provider").trim().ifEmpty { KeyKit.providerOf(endpoint) ?: KeyKit.detect(key) ?: "" }
            if (endpoint.isEmpty()) {
                if (provider.isEmpty()) return null to "Entry ${i + 1} needs an \"endpoint\" (or a key Codeo can recognise)."
                endpoint = Providers.preset(provider).first
            }
            if (!endpoint.startsWith("http")) return null to "Entry ${i + 1}: the endpoint must start with http."
            if (provider.isEmpty()) provider = KeyKit.providerOf(endpoint) ?: "custom"
            out.add(Prof(o.optString("name").trim().ifEmpty { model.substringAfterLast('/') }.take(40), provider, endpoint, model, key))
        }
        return out to ""
    }
}
