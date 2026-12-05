package com.kryptx.analyzer

import android.annotation.SuppressLint
import android.content.Context
import android.webkit.JavascriptInterface
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.webkit.WebViewAssetLoader
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

/**
 * The React web UI (assets/web) shows live previews and agent-made pages inside a WebView. It talks to the app through
 * this object (window.KryptxAndroid). Only what the preview needs is real; the rest answers with empty values.
 */
class PreviewBridge(private val ctx: Context, private val engine: Engine, private val settings: Settings) {
    private fun newestHtml(): File? {
        val roots = listOf(engine.workDir, engine.outDir)
        var best: File? = null
        for (r in roots) {
            val cands = (r.listFiles() ?: emptyArray()).flatMap { f -> if (f.isDirectory && !f.name.startsWith(".")) (f.listFiles()?.toList() ?: emptyList()) else listOf(f) }
            for (f in cands) {
                if (f.isFile && (f.extension.equals("html", true) || f.extension.equals("htm", true)) && (best == null || f.lastModified() > best.lastModified())) best = f
            }
        }
        return best
    }

    @JavascriptInterface
    fun state(): String = JSONObject()
        .put("version", BuildConfigVersion.name(ctx)).put("provider", settings.provider).put("model", settings.model).put("endpoint", settings.endpoint)
        .put("perm", settings.perm.id).put("thinking", settings.thinking).put("dir", engine.workDir.path).put("needsKey", settings.needsKey)
        .put("welcomed", true).put("runtime", "Termux (python3)").toString()

    @JavascriptInterface
    fun preview(): String = newestHtml()?.takeIf { it.length() < 2_000_000 }?.readText().orEmpty()

    @JavascriptInterface fun set(k: String, v: String): String = state()
    @JavascriptInterface fun send(p: String, f: String): String = ""
    @JavascriptInterface fun cancel(): String = ""
    @JavascriptInterface fun answer(v: String): String = ""
    @JavascriptInterface fun chats(): String = JSONArray().toString()
    @JavascriptInterface fun loadChat(id: String): String = JSONArray().toString()
    @JavascriptInterface fun newChat(): String = ""
    @JavascriptInterface fun ext(a: String, arg: String): String = "Skills, plugins and MCP servers are managed on the desktop app."
    @JavascriptInterface fun pickFiles(): String = JSONArray().toString()
}

/** Reads the app's own version for the preview screen. */
object BuildConfigVersion {
    fun name(ctx: Context): String = try {
        ctx.packageManager.getPackageInfo(ctx.packageName, 0).versionName ?: ""
    } catch (e: Exception) {
        ""
    }
}

/** A WebView that serves assets/web over https://appassets.androidplatform.net (module scripts do not load from file://). */
@SuppressLint("SetJavaScriptEnabled")
fun createPreviewWebView(ctx: Context, bridge: PreviewBridge): WebView {
    val loader = WebViewAssetLoader.Builder().addPathHandler("/assets/", WebViewAssetLoader.AssetsPathHandler(ctx)).build()
    return WebView(ctx).apply {
        settings.javaScriptEnabled = true
        settings.domStorageEnabled = true
        settings.allowFileAccess = false
        settings.allowContentAccess = false
        addJavascriptInterface(bridge, "KryptxAndroid")
        webViewClient = object : WebViewClient() {
            override fun shouldInterceptRequest(view: WebView, request: WebResourceRequest): WebResourceResponse? = loader.shouldInterceptRequest(request.url)
        }
        loadUrl("https://appassets.androidplatform.net/assets/web/index.html#/preview")
    }
}
