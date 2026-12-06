package com.kryptx.analyzer

import android.content.Context
import org.json.JSONArray
import org.json.JSONObject

data class Skill(val name: String, val description: String, val body: String, val builtIn: Boolean)

/** Skills are short playbooks the agent loads when they match a task. Built-in ones ship in the app; you can add your own. */
class SkillStore(private val ctx: Context) {
    private val p = ctx.getSharedPreferences("codeo_skills", Context.MODE_PRIVATE)

    fun builtIn(): List<Skill> = (ctx.assets.list("skills") ?: emptyArray()).sorted().mapNotNull { n ->
        val text = ctx.assets.open("skills/$n").bufferedReader().use { it.readText() }
        val m = Regex("^---\\s*\\n(.*?)\\n---\\s*\\n(.*)$", RegexOption.DOT_MATCHES_ALL).find(text) ?: return@mapNotNull null
        fun field(k: String) = Regex("^$k:\\s*(.*)$", RegexOption.MULTILINE).find(m.groupValues[1])?.groupValues?.get(1)?.trim().orEmpty()
        Skill(field("name").ifEmpty { n.removeSuffix(".md") }, field("description"), m.groupValues[2].trim(), true)
    }

    fun custom(): List<Skill> {
        val a = try { JSONArray(p.getString("custom", "[]")) } catch (e: Exception) { JSONArray() }
        return (0 until a.length()).map { val o = a.getJSONObject(it); Skill(o.optString("name"), o.optString("description"), o.optString("body"), false) }
    }

    fun all(): List<Skill> = builtIn() + custom()

    private fun disabled(): Set<String> = (p.getString("off", "") ?: "").split("\n").filter { it.isNotBlank() }.toSet()

    fun enabled(name: String) = name !in disabled()

    fun setEnabled(name: String, on: Boolean) {
        val d = disabled().toMutableSet()
        if (on) d.remove(name) else d.add(name)
        p.edit().putString("off", d.joinToString("\n")).apply()
    }

    fun add(name: String, description: String, body: String) {
        val clean = name.trim().lowercase().replace(Regex("[^a-z0-9]+"), "-").trim('-')
        if (clean.isEmpty() || body.isBlank()) return
        val rest = custom().filter { it.name != clean }
        save(rest + Skill(clean, description.trim(), body.trim(), false))
    }

    fun remove(name: String) = save(custom().filter { it.name != name })

    private fun save(list: List<Skill>) {
        val a = JSONArray()
        list.forEach { a.put(JSONObject().put("name", it.name).put("description", it.description).put("body", it.body)) }
        p.edit().putString("custom", a.toString()).apply()
    }

    /** The file the engine reads: only enabled skills. */
    fun json(): String {
        val arr = JSONArray()
        all().filter { enabled(it.name) }.forEach { arr.put(JSONObject().put("name", it.name).put("description", it.description).put("body", it.body).put("pinned", false)) }
        return JSONObject().put("skills", arr).toString()
    }
}
