package com.kryptx.analyzer

import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.net.HttpURLConnection
import java.net.URL

/**
 * Chat mode talks to the model's HTTP API directly (OpenAI-compatible, streamed), so it needs neither Termux nor
 * Python. Code, Terminal and Build still use the engine.
 */
object DirectChat {
    @Volatile var cancelled = false

    private val imageExt = setOf("png", "jpg", "jpeg", "webp", "gif")

    const val SYSTEM = "You are Codeo, a friendly, capable assistant. Answer clearly and honestly. Use Markdown, and put code in fenced code blocks with the language name. Keep answers as short as the question allows. " +
        "When you need the user to choose between options before you can continue, ask with a fenced block exactly like ```ask\n{\"questions\":[{\"q\":\"Question?\",\"options\":[\"Option one\",\"Option two\"]}]}\n``` (1 to 4 questions, 2 to 4 short options each), then stop and wait. Do not use that block otherwise. After a normal answer you may end with a fenced block ```next\n[\"Short follow-up one\",\"Short follow-up two\"]\n``` holding 2 or 3 short follow-up questions the user might ask next."

    private fun content(text: String, files: List<File>): Any {
        if (files.isEmpty()) return text
        val parts = JSONArray()
        val sb = StringBuilder(text)
        files.take(8).forEach { f ->
            val e = f.extension.lowercase()
            if (e in imageExt && f.length() < 8_000_000) {
                val mime = if (e == "jpg") "jpeg" else e
                val b64 = android.util.Base64.encodeToString(f.readBytes(), android.util.Base64.NO_WRAP)
                parts.put(JSONObject().put("type", "image_url").put("image_url", JSONObject().put("url", "data:image/$mime;base64,$b64")))
            } else if (e == "zip" && f.length() < 50_000_000) {
                sb.append("\n\n[Zip file: ${f.name}]\n").append(zipSummary(f))
            } else if (f.length() < 200_000) {
                val t = runCatching { f.readText() }.getOrNull()
                if (t != null && t.none { it == '\u0000' }) sb.append("\n\n[File: ${f.name}]\n").append(t.take(60_000))
            }
        }
        parts.put(0, JSONObject().put("type", "text").put("text", sb.toString()))
        return parts
    }

    /** Lists a zip and includes the text of its small text files, so the model can read what is inside. */
    fun zipSummary(f: File): String {
        val out = StringBuilder()
        var budget = 120_000
        try {
            java.util.zip.ZipFile(f).use { z ->
                val all = z.entries().toList().filter { !it.isDirectory }
                out.appendLine("${all.size} files:")
                all.take(200).forEach { out.appendLine("- ${it.name} (${it.size} bytes)") }
                val textExt = setOf("txt", "md", "json", "xml", "html", "css", "js", "ts", "py", "kt", "java", "rs", "c", "cpp", "h", "go", "sh", "yml", "yaml", "toml", "csv", "gradle", "properties")
                for (en in all.take(60)) {
                    if (budget <= 0) break
                    if (en.name.substringAfterLast('.', "").lowercase() !in textExt || en.size > 30_000) continue
                    val t = z.getInputStream(en).bufferedReader().use { it.readText() }.take(minOf(20_000, budget))
                    budget -= t.length
                    out.append("\n--- ${en.name} ---\n").append(t).append('\n')
                }
            }
        } catch (e: Exception) {
            out.append("(could not read the zip: ${e.message})")
        }
        return out.toString()
    }

    private class R(val err: String?, val transient: Boolean, val emitted: Boolean)

    /** Blocking. Calls [onDelta] with each piece of the answer. Returns null on success, else an error message. */
    fun stream(endpoint: String, key: String, model: String, system: String, history: List<Pair<String, String>>, files: List<File>, onThought: (String) -> Unit, onDelta: (String) -> Unit): String? {
        cancelled = false
        val msgs = JSONArray()
        val sys = if (system.isBlank()) SYSTEM else SYSTEM + "\n\n" + system
        msgs.put(JSONObject().put("role", "system").put("content", sys))
        val h = history.takeLast(40)
        h.forEachIndexed { i, (role, text) ->
            val last = i == h.lastIndex && role == "user"
            msgs.put(JSONObject().put("role", role).put("content", if (last) content(text, files) else text))
        }
        val body = JSONObject().put("model", model).put("messages", msgs).put("stream", true).toString().toByteArray()
        var r = attempt(endpoint, key, body, onThought, onDelta)
        if (r.transient && !r.emitted && !cancelled) {
            Thread.sleep(900)
            r = attempt(endpoint, key, body, onThought, onDelta)
        }
        return r.err
    }

    private fun open(url: String, key: String): HttpURLConnection = (URL(url).openConnection() as HttpURLConnection).apply {
        requestMethod = "POST"
        instanceFollowRedirects = false
        connectTimeout = 15_000
        readTimeout = 120_000
        doOutput = true
        setRequestProperty("Content-Type", "application/json")
        setRequestProperty("Accept", "text/event-stream")
        setRequestProperty("User-Agent", "kryptx-ai/1.0")
        if (key.isNotEmpty()) setRequestProperty("Authorization", "Bearer $key")
    }

    private fun attempt(endpoint: String, key0: String, body: ByteArray, onThought: (String) -> Unit, onDelta: (String) -> Unit): R {
        val key = key0.trim()
        var c: HttpURLConnection? = null
        var emitted = false
        try {
            var url = endpoint
            var code = 0
            // follow redirects ourselves so the Authorization header is never dropped
            for (hop in 0..4) {
                c = open(url, key)
                c.outputStream.use { it.write(body) }
                code = c.responseCode
                if (code in listOf(301, 302, 303, 307, 308)) {
                    val loc = c.getHeaderField("Location") ?: return R("The server sent a redirect with no address.", false, false)
                    c.disconnect()
                    url = URL(URL(url), loc).toString()
                    continue
                }
                break
            }
            val conn = c!!
            if (code !in 200..299) {
                val err = runCatching { conn.errorStream?.bufferedReader()?.use { it.readText() } }.getOrNull().orEmpty()
                val msg = runCatching { JSONObject(err).let { j -> j.optJSONObject("error")?.optString("message") ?: j.optString("message") } }.getOrNull().orEmpty()
                val hint = when {
                    code == 401 || code == 403 -> if (key.isEmpty()) " (no API key is set: Settings > Model)" else " (the provider rejected the key; check it in Settings > Model, and that it belongs to ${runCatching { URL(url).host }.getOrDefault("this provider")})"
                    code == 429 -> " (rate limit: wait a moment or switch model)"
                    code == 404 -> " (model or address not found)"
                    else -> ""
                }
                return R("HTTP $code: ${(msg.ifBlank { err }).take(300)}$hint", code in 500..599, false)
            }
            val raw = StringBuilder()
            conn.inputStream.bufferedReader().use { r ->
                while (true) {
                    if (cancelled) return R(null, false, emitted)
                    val line = r.readLine() ?: break
                    if (line.startsWith("data:")) {
                        val dd = line.removePrefix("data:").trim()
                        if (dd == "[DONE]") break
                        val delta = runCatching { JSONObject(dd).optJSONArray("choices")?.optJSONObject(0)?.optJSONObject("delta") }.getOrNull()
                        val think = (delta?.optString("reasoning_content", "").orEmpty().ifEmpty { delta?.optString("reasoning", "").orEmpty() })
                        if (think.isNotEmpty() && think != "null") onThought(think)
                        val piece = delta?.optString("content", "").orEmpty()
                        if (piece.isNotEmpty() && piece != "null") { emitted = true; onDelta(piece) }
                    } else if (line.isNotBlank() && !line.startsWith(":") && !line.startsWith("event:")) raw.appendLine(line)
                }
            }
            if (!emitted && raw.isNotBlank()) {
                val j = runCatching { JSONObject(raw.toString()) }.getOrNull()
                val text = j?.optJSONArray("choices")?.optJSONObject(0)?.optJSONObject("message")?.optString("content").orEmpty()
                val e = j?.optJSONObject("error")?.optString("message").orEmpty()
                if (text.isNotEmpty()) onDelta(text) else return R(e.ifBlank { "The model sent no answer." }, false, false)
            } else if (!emitted) return R("The model sent no answer.", false, false)
            return R(null, false, true)
        } catch (e: Exception) {
            if (cancelled) return R(null, false, emitted)
            val net = e is java.net.SocketException || e is javax.net.ssl.SSLException || e is java.io.EOFException
            val msg = when {
                e is java.net.UnknownHostException -> "No internet connection (could not reach ${runCatching { URL(endpoint).host }.getOrDefault("the server")})."
                e is java.net.SocketTimeoutException -> "The model took too long to answer."
                net && emitted -> "The connection dropped while the answer was coming in. What arrived is kept; tap the retry icon to ask again."
                net -> "The connection dropped. Check your internet and tap retry."
                else -> e.message ?: e.toString()
            }
            return R(msg, net || e is java.net.SocketTimeoutException, emitted)
        } finally {
            c?.disconnect()
        }
    }
}
