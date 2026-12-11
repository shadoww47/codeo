package com.codeo.app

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

    /**
     * Chat list without opening every chat. A small encrypted index remembers each chat's title and time together with
     * the file's last-modified stamp; only chats that changed since are read and decrypted again.
     */
    fun list(): List<ChatMeta> {
        val idx = File(dir, "index.dat")
        val known = HashMap<String, Pair<Long, ChatMeta>>()
        try {
            if (idx.isFile) {
                val arr = JSONArray(Crypto.dec(idx.readText()))
                for (i in 0 until arr.length()) {
                    val o = arr.getJSONObject(i)
                    known[o.getString("id")] = o.getLong("mod") to ChatMeta(o.getString("id"), o.optString("title"), o.optLong("updated"), o.optString("project"))
                }
            }
        } catch (e: Exception) {
            known.clear()
        }
        var changed = false
        val out = ArrayList<ChatMeta>()
        val seen = HashSet<String>()
        for (f in dir.listFiles { x -> x.extension == "json" } ?: emptyArray()) {
            val id = f.nameWithoutExtension
            val mod = f.lastModified()
            val hit = known[id]
            if (hit != null && hit.first == mod) { out.add(hit.second); seen.add(id); continue }
            try {
                val o = JSONObject(Crypto.dec(f.readText()))
                val m = ChatMeta(o.getString("id"), o.optString("title"), o.optLong("updated"), o.optString("project"))
                known[id] = mod to m
                out.add(m)
                seen.add(id)
                changed = true
            } catch (e: Exception) {
            }
        }
        if (known.keys.any { it !in seen }) changed = true
        if (changed) {
            try {
                val arr = JSONArray()
                out.forEach { m -> arr.put(JSONObject().put("id", m.id).put("title", m.title).put("updated", m.updated).put("project", m.project).put("mod", known[m.id]?.first ?: 0L)) }
                idx.writeText(Crypto.enc(arr.toString()))
            } catch (e: Exception) {
            }
        }
        return out.sortedByDescending { it.updated }
    }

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
