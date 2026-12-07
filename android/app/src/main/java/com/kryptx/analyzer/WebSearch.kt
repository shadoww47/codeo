package com.kryptx.analyzer

import java.net.HttpURLConnection
import java.net.URL
import java.net.URLDecoder

/** Small web search for chat mode: top DuckDuckGo results, used as sources for the answer. */
object WebSearch {
    data class Hit(val title: String, val url: String, val snippet: String)

    private fun clean(s: String) = android.text.Html.fromHtml(s, android.text.Html.FROM_HTML_MODE_LEGACY).toString().trim()

    /** Blocking. Returns up to [max] results, or an empty list if the search failed. */
    fun run(query: String, max: Int = 5): List<Hit> = try {
        val q = java.net.URLEncoder.encode(query.take(200), "UTF-8")
        val c = (URL("https://html.duckduckgo.com/html/?q=$q").openConnection() as HttpURLConnection).apply {
            connectTimeout = 8000
            readTimeout = 10000
            setRequestProperty("User-Agent", "Mozilla/5.0 (Android) Codeo")
        }
        if (c.responseCode !in 200..299) emptyList() else {
            val html = c.inputStream.bufferedReader().use { it.readText() }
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

    fun context(hits: List<Hit>): String = hits.withIndex().joinToString("\n") { (i, h) -> "[${i + 1}] ${h.title} (${h.url})\n${h.snippet}" }
}
