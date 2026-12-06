package com.kryptx.analyzer

import android.content.Context
import org.json.JSONArray
import org.json.JSONObject

data class SavedPrompt(val title: String, val body: String, val builtIn: Boolean)

/** Reusable prompts. Words in {braces} become fields you fill in before the prompt goes to the message box. */
class PromptStore(ctx: Context) {
    private val p = ctx.getSharedPreferences("codeo_prompts", Context.MODE_PRIVATE)

    val builtIn = listOf(
        SavedPrompt("Explain this code", "Explain this {language} code step by step as if I am a beginner:\n\n{code}", true),
        SavedPrompt("Write unit tests", "Write unit tests for {file or function}. Use {test framework}. Cover normal cases, edge cases and errors.", true),
        SavedPrompt("Fix this error", "I get this error in {language}:\n\n{error message}\n\nExplain the cause and show the fix.", true),
        SavedPrompt("Convert code", "Convert this code from {from language} to {to language} and keep it idiomatic:\n\n{code}", true),
        SavedPrompt("Lesson plan", "Teach me {topic} in {days} days. Give a short lesson with a small exercise for each day, and the answers at the end.", true),
        SavedPrompt("Quiz me", "Ask me 5 questions about {topic}, one at a time, wait for my answer, then tell me if I was right and why.", true),
        SavedPrompt("Build a small app", "Create a {kind of app} using {language or framework}. Keep it simple, put the files in the project folder, then run it and show me how to use it.", true),
        SavedPrompt("Review my code", "Review this code for bugs, security problems and readability. List the most important issues first:\n\n{code}", true),
        SavedPrompt("Summarize", "Summarize this in {number} bullet points:\n\n{text}", true),
        SavedPrompt("Write a commit message", "Write a clear git commit message (short title, then why) for this change:\n\n{diff or description}", true),
    )

    fun custom(): List<SavedPrompt> {
        val a = try { JSONArray(p.getString("custom", "[]")) } catch (e: Exception) { JSONArray() }
        return (0 until a.length()).map { val o = a.getJSONObject(it); SavedPrompt(o.optString("title"), o.optString("body"), false) }
    }

    fun all() = custom() + builtIn

    fun add(title: String, body: String) {
        if (title.isBlank() || body.isBlank()) return
        save(custom().filter { it.title != title.trim() } + SavedPrompt(title.trim(), body.trim(), false))
    }

    fun remove(title: String) = save(custom().filter { it.title != title })

    private fun save(l: List<SavedPrompt>) {
        val a = JSONArray()
        l.forEach { a.put(JSONObject().put("title", it.title).put("body", it.body)) }
        p.edit().putString("custom", a.toString()).apply()
    }

    companion object {
        private val v = Regex("\\{([^{}\\n]{1,40})\\}")

        /** The distinct {fields} of a prompt, in order. */
        fun fields(body: String): List<String> = v.findAll(body).map { it.groupValues[1] }.distinct().toList()

        fun fill(body: String, values: Map<String, String>): String = v.replace(body) { m -> values[m.groupValues[1]]?.takeIf { it.isNotBlank() } ?: m.value }
    }
}
