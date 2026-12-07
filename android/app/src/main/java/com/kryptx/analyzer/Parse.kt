package com.kryptx.analyzer

enum class Kind { USER, TEXT, STEP, RESULT, ERROR, THOUGHT, CODE, OK, PLAN, DIFF }

data class Item(val id: Long, val kind: Kind, val text: String, val lang: String = "")

private var counter = 1L
fun newItem(kind: Kind, text: String, lang: String = "") = Item(counter++, kind, text, lang)

/** Engine line grammar (same as the terminal and web UIs). */
fun classify(line: String): Kind = when {
    line.startsWith("\u2610 ") || line.startsWith("\u2611 ") -> Kind.PLAN
    line.startsWith("\u0394 ") || line.startsWith("\u2502") -> Kind.DIFF
    line.startsWith("~ ") -> Kind.THOUGHT
    line.startsWith("● ") -> Kind.STEP
    line.startsWith("  └") || line.startsWith("    ") -> Kind.RESULT
    line.startsWith("! ") -> Kind.ERROR
    line.startsWith("✔ ") -> Kind.OK
    else -> Kind.TEXT
}

fun strip(line: String, kind: Kind): String = when (kind) {
    Kind.THOUGHT, Kind.STEP, Kind.ERROR, Kind.OK -> line.drop(2)
    Kind.PLAN -> line
    Kind.DIFF -> if (line.startsWith("\u0394 ")) line.drop(2) else line.drop(1)
    Kind.RESULT -> line.replace(Regex("^ {2}└ ?"), "").replace(Regex("^ {4}"), "")
    else -> line
}

fun lineCode(kind: Kind): Int = when (kind) {
    Kind.USER -> 0
    Kind.STEP -> 2
    Kind.RESULT -> 3
    Kind.ERROR -> 6
    Kind.THOUGHT -> 8
    Kind.PLAN -> 9
    Kind.DIFF -> 10
    else -> 1
}

/** Folds engine lines into display items: results join into one block, fenced code becomes a code item. */
class Folder {
    val items = ArrayList<Item>()
    private var inCode = false

    fun push(line: String) {
        val last = items.lastOrNull()
        if (line.trim().startsWith("```")) {
            if (inCode) {
                inCode = false
            } else {
                inCode = true
                items.add(newItem(Kind.CODE, "", line.trim().removePrefix("```").trim().substringBefore(' ').lowercase()))
            }
            return
        }
        if (inCode) {
            val c = items.removeAt(items.lastIndex)
            items.add(c.copy(text = if (c.text.isEmpty()) line else c.text + "\n" + line))
            return
        }
        if (line.isBlank() && (last == null || last.kind != Kind.TEXT || last.text.isEmpty())) return
        val kind = classify(line)
        val text = strip(line, kind)
        when {
            kind == Kind.PLAN -> {
                if (last?.kind == Kind.PLAN) items[items.lastIndex] = last.copy(text = last.text + "\n" + text)
                else {
                    val old = items.indexOfLast { x -> x.kind == Kind.PLAN }
                    if (old >= 0) items.removeAt(old)
                    items.add(newItem(kind, text))
                }
            }
            kind == Kind.DIFF && !line.startsWith("\u0394 ") && last?.kind == Kind.DIFF -> items[items.lastIndex] = last.copy(text = last.text + "\n" + text)
            kind == Kind.RESULT && last?.kind == Kind.RESULT -> items[items.lastIndex] = last.copy(text = last.text + "\n" + text)
            kind == Kind.TEXT && last?.kind == Kind.TEXT -> items[items.lastIndex] = last.copy(text = last.text + "\n" + text)
            kind == Kind.THOUGHT && last?.kind == Kind.THOUGHT -> items[items.lastIndex] = last.copy(text = last.text + " " + text)
            else -> items.add(newItem(kind, text))
        }
    }

    fun restore(lines: List<ChatLine>) {
        items.clear()
        inCode = false
        for (l in lines) if (l.k == 0) items.add(newItem(Kind.USER, l.t)) else push(l.t)
    }
}

/** Splits a growing buffer into complete lines; the unfinished tail is returned as `rest`. */
fun takeLines(buf: String): Pair<List<String>, String> {
    val parts = buf.replace("\r\n", "\n").split("\n")
    return parts.dropLast(1) to parts.last()
}
