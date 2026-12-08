package com.kryptx.analyzer

import java.net.HttpURLConnection
import java.net.URL
import java.net.URLDecoder
import org.json.JSONObject

/** Free web search for chat mode. Chain: your SearXNG (if set) -> DuckDuckGo -> Wikipedia. Links in a message are read through r.jina.ai. */
object WebSearch {
    data class Hit(val title: String, val url: String, val snippet: String)

    private fun clean(s: String) = android.text.Html.fromHtml(s, android.text.Html.FROM_HTML_MODE_LEGACY).toString().trim()

    private fun get(url: String, ms: Int = 10000, accept: String = "*/*"): String? = try {
        val c = (URL(url).openConnection() as HttpURLConnection).apply {
            connectTimeout = 8000
            readTimeout = ms
            setRequestProperty("User-Agent", "Mozilla/5.0 (Android) Codeo")
            setRequestProperty("Accept", accept)
        }
        if (c.responseCode !in 200..299) null else c.inputStream.bufferedReader().use { it.readText() }
    } catch (e: Exception) {
        null
    }

    private fun enc(s: String) = java.net.URLEncoder.encode(s.take(200), "UTF-8")

    /** Blocking. Returns up to [max] results from the first provider that has any. */
    fun run(query: String, searx: String = "", max: Int = 5): List<Hit> {
        if (searx.isNotBlank()) searx(query, searx, max).takeIf { it.isNotEmpty() }?.let { return it }
        duck(query, max).takeIf { it.isNotEmpty() }?.let { return it }
        return wiki(query, max)
    }

    fun searx(query: String, base: String, max: Int): List<Hit> = try {
        var b = base.trim().trimEnd('/')
        if (!b.startsWith("http")) b = "https://$b"
        val body = get("$b/search?q=${enc(query)}&format=json", 12000, "application/json")
        val arr = JSONObject(body ?: "{}").optJSONArray("results")
        (0 until (arr?.length() ?: 0)).mapNotNull { i ->
            val o = arr!!.getJSONObject(i)
            val u = o.optString("url")
            if (u.startsWith("http")) Hit(clean(o.optString("title")), u, clean(o.optString("content"))) else null
        }.take(max)
    } catch (e: Exception) {
        emptyList()
    }

    fun duck(query: String, max: Int): List<Hit> = try {
        val html = get("https://html.duckduckgo.com/html/?q=${enc(query)}")
        if (html == null) emptyList() else {
            val link = Regex("""<a[^>]*class="result__a"[^>]*href="([^"]+)"[^>]*>(.*?)</a>""", RegexOption.DOT_MATCHES_ALL)
            val snip = Regex("""class="result__snippet"[^>]*>(.*?)</a>""", RegexOption.DOT_MATCHES_ALL).findAll(html).map { clean(it.groupValues[1]) }.toList()
            link.findAll(html).mapIndexedNotNull { i, m ->
                var u = m.groupValues[1].replace("&amp;", "&")
                if (u.contains("uddg=")) u = URLDecoder.decode(u.substringAfter("uddg=").substringBefore("&"), "UTF-8")
                if (u.startsWith("//")) u = "https:$u"
                if (!u.startsWith("http")) null else Hit(clean(m.groupValues[2]), u, snip.getOrNull(i).orEmpty())
            }.take(max).toList()
        }
    } catch (e: Exception) {
        emptyList()
    }

    fun wiki(query: String, max: Int): List<Hit> = try {
        val body = get("https://en.wikipedia.org/w/api.php?action=query&list=search&srsearch=${enc(query)}&srlimit=$max&format=json&utf8=1")
        val arr = JSONObject(body ?: "{}").optJSONObject("query")?.optJSONArray("search")
        (0 until (arr?.length() ?: 0)).map { i ->
            val o = arr!!.getJSONObject(i)
            val t = o.optString("title")
            Hit(t, "https://en.wikipedia.org/wiki/" + t.replace(' ', '_'), clean(o.optString("snippet")))
        }
    } catch (e: Exception) {
        emptyList()
    }

    /** Web addresses written in a message (at most 3). */
    fun links(text: String): List<String> =
        Regex("""https?://[^\s<>"')\]]+""").findAll(text).map { it.value.trimEnd('.', ',', ';') }.distinct().take(3).toList()

    /** Reads one page as plain text through the free r.jina.ai reader. */
    fun read(url: String, githubToken: String = ""): String? {
        val m = Regex("""^https?://github\.com/([\w.-]+)/([\w.-]+)/?$""").find(url)
        if (m != null) githubReadme(m.groupValues[1], m.groupValues[2].removeSuffix(".git"), githubToken)?.let { return it }
        return jina(url)
    }

    /** The README of a GitHub repository through the API (uses your token when set, which also allows private repos). */
    private fun githubReadme(owner: String, repo: String, token: String): String? = try {
        val c = (URL("https://api.github.com/repos/$owner/$repo/readme").openConnection() as HttpURLConnection).apply {
            connectTimeout = 8000; readTimeout = 10000
            setRequestProperty("Accept", "application/vnd.github.raw+json")
            setRequestProperty("User-Agent", "Codeo")
            if (token.isNotBlank()) setRequestProperty("Authorization", "Bearer $token")
        }
        if (c.responseCode !in 200..299) null else "README of $owner/$repo\n" + c.inputStream.bufferedReader().use { it.readText() }.take(6000)
    } catch (e: Exception) {
        null
    }

    private fun jina(url: String): String? = get("https://r.jina.ai/$url", 20000, "text/plain")?.trim()?.take(6000)?.ifBlank { null }

    fun context(hits: List<Hit>): String = hits.withIndex().joinToString("\n") { (i, h) -> "[${i + 1}] ${h.title} (${h.url})\n${h.snippet}" }
}
