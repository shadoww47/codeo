package com.kryptx.analyzer

import android.content.Context
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

/** One saved line. k: 0 you, 1 text, 2 step, 3 result, 6 error, 8 thought (same codes as the desktop app). */
data class ChatLine(val k: Int, val t: String)

data class ChatMeta(val id: String, val title: String, val updated: Long, val project: String = "")

class ChatStore(context: Context) {
    private val dir = File(context.filesDir, "chats").apply { mkdirs() }

    fun newId(): String = System.currentTimeMillis().toString(36) + (0..2).map { "abcdefghijklmnopqrstuvwxyz0123456789".random() }.joinToString("")

    fun save(id: String, title: String, lines: List<ChatLine>, project: String = "") {
        if (lines.isEmpty()) return
        val arr = JSONArray()
        lines.takeLast(3000).forEach { arr.put(JSONObject().put("k", it.k).put("t", it.t)) }
        val o = JSONObject().put("id", id).put("title", title).put("updated", System.currentTimeMillis() / 1000).put("project", project).put("lines", arr)
        File(dir, "$id.json").writeText(Crypto.enc(o.toString()))
    }

    fun load(id: String): Pair<String, List<ChatLine>>? {
        val f = File(dir, "$id.json")
        if (!f.isFile) return null
        return try {
            val o = JSONObject(Crypto.dec(f.readText()))
            val a = o.getJSONArray("lines")
            o.optString("title") to (0 until a.length()).map { ChatLine(a.getJSONObject(it).getInt("k"), a.getJSONObject(it).getString("t")) }
        } catch (e: Exception) {
            null
        }
    }

    fun list(): List<ChatMeta> = (dir.listFiles { f -> f.extension == "json" } ?: emptyArray()).mapNotNull {
        try {
            val o = JSONObject(Crypto.dec(it.readText()))
            ChatMeta(o.getString("id"), o.optString("title"), o.optLong("updated"), o.optString("project"))
        } catch (e: Exception) {
            null
        }
    }.sortedByDescending { it.updated }

    fun rename(id: String, title: String) {
        val f = File(dir, "$id.json")
        try {
            val o = JSONObject(Crypto.dec(f.readText()))
            o.put("title", title.trim().take(80))
            f.writeText(Crypto.enc(o.toString()))
        } catch (e: Exception) {
        }
    }

    fun delete(id: String) {
        File(dir, "$id.json").delete()
    }
}
