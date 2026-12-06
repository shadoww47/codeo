package com.kryptx.analyzer

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.withStyle

/**
 * Small syntax highlighter for chat code blocks. It knows the comment, string and keyword
 * rules of the main language families and falls back to a generic C-like/script mix, so any
 * language gets sensible colours.
 */
object Highlight {
    private class Family(val line: List<String>, val block: Pair<String, String>?, val kw: Set<String>, val ci: Boolean = false)

    private fun w(s: String) = s.split(' ', '\n').filter { it.isNotEmpty() }.toSet()

    private val cLike = w("""if else for while do switch case default break continue return goto sizeof typedef struct union enum class interface extends implements new delete this super static const final void int long short char float double bool boolean true false null nullptr public private protected virtual override abstract try catch finally throw throws import package namespace using template typename inline volatile extern unsigned signed async await yield let var function export from as of in instanceof typeof undefined fun val when is object companion data sealed open lateinit suspend operator impl trait fn mut pub use mod match loop crate self Self where dyn ref move unsafe func defer go chan map range select type iota string byte rune error any""")
    private val py = w("""and as assert async await break class continue def del elif else except finally for from global if import in is lambda nonlocal not or pass raise return try while with yield True False None self cls match case print""")
    private val lua = w("""and break do else elseif end false for function goto if in local nil not or repeat return then true until while""")
    private val sh = w("""if then else elif fi for while until do done case esac in function select time return exit break continue export local readonly declare unset alias source cd echo printf test eval exec trap shift read pkg apt apk npm pip git cargo make sudo""")
    private val sql = w("""select from where insert into values update set delete create table drop alter add index join left right inner outer full on group by order having limit offset union all distinct as and or not null is in like between exists case when then else end primary key foreign references default unique check begin commit rollback""")
    private val web = w("""html head body div span script style a p ul ol li h1 h2 h3 h4 table tr td th form input button img link meta title section nav header footer main svg path""")
    private val rb = w("""BEGIN END alias and begin break case class def defined do else elsif end ensure false for if in module next nil not or redo rescue retry return self super then true undef unless until when while yield require puts attr_accessor""")

    private val families: Map<String, Family> = buildMap {
        val c = Family(listOf("//"), "/*" to "*/", cLike)
        for (l in "c cpp c++ cc h hpp java kotlin kt kts scala swift go golang rust rs js javascript jsx ts typescript tsx dart cs csharp php groovy gradle objc zig solidity json5 jsonc".split(' ')) put(l, c)
        val p = Family(listOf("#"), null, py)
        for (l in "python py python3 pyi ruby-ish".split(' ')) put(l, p)
        val r = Family(listOf("#"), null, rb)
        for (l in "ruby rb perl pl r yaml yml toml ini conf properties dockerfile makefile make cmake".split(' ')) put(l, Family(listOf("#"), null, if (l == "ruby" || l == "rb") rb else if (l == "perl" || l == "pl") sh + py else emptySet()))
        put("r", r)
        put("lua", Family(listOf("--"), "--[[" to "]]", lua))
        put("luau", Family(listOf("--"), "--[[" to "]]", lua))
        val s = Family(listOf("#"), null, sh)
        for (l in "sh bash zsh shell console termux fish powershell ps1".split(' ')) put(l, s)
        put("sql", Family(listOf("--"), "/*" to "*/", sql, ci = true))
        for (l in "html xml svg xhtml vue".split(' ')) put(l, Family(emptyList(), "<!--" to "-->", web))
        put("css", Family(emptyList(), "/*" to "*/", emptySet()))
        put("scss", Family(listOf("//"), "/*" to "*/", emptySet()))
        for (l in "asm nasm s".split(' ')) put(l, Family(listOf(";", "#"), null, emptySet()))
        put("haskell", Family(listOf("--"), "{-" to "-}", w("module import where let in if then else case of do data type class instance deriving newtype")))
        put("hs", get("haskell")!!)
        put("elixir", Family(listOf("#"), null, w("def defp defmodule do end if else case cond fn when with import alias use require true false nil")))
        put("matlab", Family(listOf("%"), null, w("function end if else elseif for while return switch case otherwise")))
        put("vb", Family(listOf("'"), null, w("Dim As Sub Function End If Then Else For Next While Return Class Public Private"), ci = true))
    }
    private val generic = Family(listOf("//", "#", "--"), "/*" to "*/", cLike + py + lua)

    class Palette(val kw: Color, val str: Color, val num: Color, val com: Color, val fn: Color)

    val dark = Palette(Color(0xFFE0907A), Color(0xFF9CCB8B), Color(0xFFE6B867), Color(0xFF8D8B84), Color(0xFF8BB8E8))
    val light = Palette(Color(0xFFB4492A), Color(0xFF2F7D4F), Color(0xFF9A6A00), Color(0xFF8B897F), Color(0xFF2B63A8))

    fun apply(code: String, lang: String, pal: Palette): AnnotatedString {
        val fam = families[lang.lowercase()] ?: generic
        if (lang.lowercase() in setOf("json", "jsonc")) return json(code, pal)
        return buildAnnotatedString {
            val n = code.length
            var i = 0
            fun plain(from: Int, to: Int) = append(code.substring(from, to))
            while (i < n) {
                val ch = code[i]
                // block comment
                val bc = fam.block
                if (bc != null && code.startsWith(bc.first, i)) {
                    val e = code.indexOf(bc.second, i + bc.first.length).let { if (it < 0) n else it + bc.second.length }
                    withStyle(SpanStyle(color = pal.com, fontStyle = FontStyle.Italic)) { append(code.substring(i, e)) }
                    i = e
                    continue
                }
                // line comment
                val lc = fam.line.firstOrNull { code.startsWith(it, i) && !(it == "#" && lang.lowercase() in setOf("c", "cpp", "c++", "cc", "h", "hpp") && false) }
                if (lc != null) {
                    val e = code.indexOf('\n', i).let { if (it < 0) n else it }
                    withStyle(SpanStyle(color = pal.com, fontStyle = FontStyle.Italic)) { append(code.substring(i, e)) }
                    i = e
                    continue
                }
                // strings
                if (ch == '"' || ch == '\'' || ch == '`') {
                    var j = i + 1
                    while (j < n && code[j] != ch && code[j] != '\n' || (j < n && ch == '`' && code[j] != ch)) {
                        if (code[j] == '\\' && j + 1 < n) j++
                        j++
                    }
                    val e = if (j < n) j + 1 else n
                    withStyle(SpanStyle(color = pal.str)) { append(code.substring(i, e)) }
                    i = e
                    continue
                }
                // numbers
                if (ch.isDigit() && (i == 0 || !(code[i - 1].isLetterOrDigit() || code[i - 1] == '_'))) {
                    var j = i + 1
                    while (j < n && (code[j].isLetterOrDigit() || code[j] == '.' || code[j] == '_')) j++
                    withStyle(SpanStyle(color = pal.num)) { append(code.substring(i, j)) }
                    i = j
                    continue
                }
                // words
                if (ch.isLetter() || ch == '_' || ch == '$' || ch == '@') {
                    var j = i + 1
                    while (j < n && (code[j].isLetterOrDigit() || code[j] == '_' || code[j] == '-' && lang.lowercase() in setOf("html", "xml", "css", "scss"))) j++
                    val word = code.substring(i, j)
                    val key = if (fam.ci) word.lowercase() else word
                    when {
                        key in fam.kw || (fam.ci && key in fam.kw) -> withStyle(SpanStyle(color = pal.kw, fontWeight = FontWeight.SemiBold)) { append(word) }
                        j < n && code[j] == '(' -> withStyle(SpanStyle(color = pal.fn)) { append(word) }
                        else -> append(word)
                    }
                    i = j
                    continue
                }
                plain(i, i + 1)
                i++
            }
        }
    }

    private fun json(code: String, pal: Palette): AnnotatedString = buildAnnotatedString {
        val re = Regex("\"(?:\\\\.|[^\"\\\\])*\"(\\s*:)?|-?\\d+(?:\\.\\d+)?(?:[eE][+-]?\\d+)?|\\btrue\\b|\\bfalse\\b|\\bnull\\b")
        var last = 0
        for (m in re.findAll(code)) {
            append(code.substring(last, m.range.first))
            val t = m.value
            val color = when {
                t.startsWith("\"") && m.groupValues[1].isNotEmpty() -> pal.fn
                t.startsWith("\"") -> pal.str
                t == "true" || t == "false" || t == "null" -> pal.kw
                else -> pal.num
            }
            withStyle(SpanStyle(color = color)) { append(t) }
            last = m.range.last + 1
        }
        append(code.substring(last))
    }
}
