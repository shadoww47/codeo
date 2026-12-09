package com.codeo.app

import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL

/** Model lists for the switcher: asks the provider's own /models endpoint, with a built-in list as fallback. */
object Models {
    private val curated = mapOf(
        "nvidia" to listOf("meta/llama-3.3-70b-instruct", "meta/llama-3.1-405b-instruct", "nvidia/llama-3.1-nemotron-70b-instruct", "deepseek-ai/deepseek-r1", "qwen/qwen2.5-coder-32b-instruct", "mistralai/mistral-large-2-instruct"),
        "groq" to listOf("llama-3.3-70b-versatile", "llama-3.1-8b-instant", "deepseek-r1-distill-llama-70b", "qwen-2.5-coder-32b", "mixtral-8x7b-32768"),
        "openrouter" to listOf("meta-llama/llama-3.3-70b-instruct", "anthropic/claude-3.5-sonnet", "openai/gpt-4o-mini", "google/gemini-flash-1.5", "deepseek/deepseek-chat", "qwen/qwen-2.5-coder-32b-instruct"),
        "gemini" to listOf("gemini-2.0-flash", "gemini-1.5-flash", "gemini-1.5-pro"),
        "openai" to listOf("gpt-4o-mini", "gpt-4o", "gpt-4.1", "gpt-4.1-mini", "o4-mini"),
        "apinex" to listOf("gpt-4o-mini", "gpt-4o"),
        "ollama" to listOf("llama3.2", "qwen2.5-coder", "deepseek-coder-v2", "mistral"),
        "lmstudio" to listOf("local-model"),
        "llamacpp" to listOf("local"),
    )

    fun builtIn(provider: String): List<String> = curated[provider] ?: emptyList()

    /** Blocking; call off the main thread. Returns the provider's model ids, or null if the request failed. */
    fun fetch(endpoint: String, key: String): List<String>? {
        val base = endpoint.substringBefore("/chat/completions").trimEnd('/')
        if (base.isEmpty()) return null
        return try {
            val c = (URL("$base/models").openConnection() as HttpURLConnection).apply {
                connectTimeout = 8000
                readTimeout = 10000
                if (key.isNotEmpty()) setRequestProperty("Authorization", "Bearer $key")
            }
            if (c.responseCode !in 200..299) return null
            val arr = JSONObject(c.inputStream.bufferedReader().use { it.readText() }).optJSONArray("data") ?: return null
            (0 until arr.length()).mapNotNull { arr.optJSONObject(it)?.optString("id")?.takeIf { s -> s.isNotEmpty() } }.sorted()
        } catch (e: Exception) {
            null
        }
    }
}
