package com.codeo.app

import android.app.Application
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.Settings as AndroidSettings
import android.os.Handler
import android.os.Looper
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import java.io.File

data class Ask(val tool: String, val what: String, val preview: String = "")

/** What the settings screens show; replaced as a whole when something changes so Compose redraws. */
data class UiSettings(val provider: String, val endpoint: String, val model: String, val apiKeySet: Boolean, val perm: Perm, val thinking: Boolean, val needsKey: Boolean, val welcomed: Boolean, val theme: String, val accent: String, val fontScale: Float, val speak: Boolean, val notify: Boolean, val lockMode: String, val lockAfter: Int, val secure: Boolean, val privacy: Boolean, val confirmFiles: Boolean, val scanSecrets: Boolean, val useMemory: Boolean = true, val userName: String = "", val fontStyle: String = "default", val haptics: Boolean = true, val defaultTab: String = "chat")

/** One line in the terminal/build log. kind: 0 command, 1 output, 2 system message. */
data class TermLine(val id: Long, val text: String, val kind: Int)

class MainViewModel(app: Application) : AndroidViewModel(app) {
    val settings = Settings(app)
    val engine = Engine(app)
    private val store = ChatStore(app)
    fun recentChats(n: Int = 3): List<ChatMeta> = try { store.list().sortedByDescending { it.updated }.take(n) } catch (e: Exception) { emptyList() }
    private val main = Handler(Looper.getMainLooper())
    private val speaker = Speaker(app)

    /** Set by the activity: true while Codeo is on screen (no notification is needed then). */
    var foreground = true

    val items = mutableStateListOf<Item>()
    val files = mutableStateListOf<File>()
    var running by mutableStateOf(false)
    var ask by mutableStateOf<Ask?>(null)
    var notice by mutableStateOf<String?>(null)
    var ui by mutableStateOf(snapshot())
    var mode by mutableStateOf(settings.mode)
    var project by mutableStateOf(settings.project)
    /** Folder whose knowledge files and notes a chat-mode conversation uses (set by "Chat with knowledge"). */
    var chatProject by mutableStateOf("")
    var showProjects by mutableStateOf(false)
    var showModels by mutableStateOf(false)
    /** Text waiting to be put into the message box (from the prompt library). */
    var draft by mutableStateOf<String?>(null)
    /** File open in the editor. */
    var editTarget by mutableStateOf<File?>(null)

    var wantFiles by mutableStateOf(false)
    /** Set by the widget, the quick tile or a shortcut intent. */
    var shortcut by mutableStateOf<String?>(null)
    var wantVoice by mutableStateOf(false)
    var showVoiceSetup by mutableStateOf(false)

    /** Ids of file edits that were undone. */
    val undone = mutableStateListOf<String>()

    /** Puts a file back the way it was before the agent wrote it. */
    fun undo(id: String) {
        viewModelScope.launch(Dispatchers.IO) {
            val msg = try {
                val o = org.json.JSONObject(File(engine.runDir, "undo/$id.json").readText())
                val f = File(o.getString("path"))
                if (o.getBoolean("existed")) f.writeText(File(engine.runDir, "undo/$id.bak").readText()) else f.delete()
                "Restored ${f.name}"
            } catch (e: Exception) {
                "Could not undo: ${e.message}"
            }
            main.post {
                if (!msg.startsWith("Could")) undone.add(id)
                notice = msg
            }
        }
    }

    /** Bumped when chats or projects change, so lists redraw. */
    var version by mutableStateOf(0)
    var incognito by mutableStateOf(false)
    /** Set when the provider answered with a rate limit or quota error. */
    var limit by mutableStateOf<String?>(null)
    /** Read the next answer aloud (voice mode). */
    var speakNext = false
    /** Web page the Web preview screen should open. */
    var siteUrl by mutableStateOf("")

    fun startIncognito() {
        persist()
        clearChat()
        incognito = true
        viewModelScope.launch(Dispatchers.IO) { engine.resetAsk() }
    }

    fun renameChat(id: String, t: String) {
        if (t.isBlank()) return
        if (id == chatId) title = t.trim().take(80)
        store.rename(id, t)
        version++
    }

    fun deleteChat(id: String) {
        store.delete(id)
        settings.pinnedChats = settings.pinnedChats - id
        if (id == chatId) clearChat()
        version++
    }

    fun folderOf(id: String): String = settings.chatFolders.firstOrNull { it.startsWith("$id\t") }?.substringAfter('\t').orEmpty()

    fun allFolders(): List<String> = settings.chatFolders.map { it.substringAfter('\t') }.filter { it.isNotBlank() }.distinct().sorted()

    fun setFolder(id: String, name: String) {
        val rest = settings.chatFolders.filterNot { it.startsWith("$id\t") }.toSet()
        settings.chatFolders = if (name.isBlank()) rest else rest + "$id\t${name.trim().take(30)}"
        version++
    }

    fun togglePinChat(id: String) {
        val s = settings.pinnedChats
        settings.pinnedChats = if (id in s) s - id else s + id
        version++
    }

    fun setUserName(n: String) {
        settings.userName = n
        settings.nameAsked = true
        refresh()
    }

    // ---- projects
    class ProjectInfo(val path: String, val name: String, val modified: Long, val pinned: Boolean)

    fun projects(archived: Boolean): List<ProjectInfo> {
        val all = LinkedHashSet<String>()
        projectsRoot.listFiles { f -> f.isDirectory }?.forEach { all.add(it.path) }
        settings.recentProjects.filter { File(it).isDirectory }.forEach { all.add(it) }
        val pins = settings.pinnedProjects
        val arc = settings.archivedProjects
        return all.filter { (it in arc) == archived }.map { ProjectInfo(it, File(it).name, File(it).lastModified(), it in pins) }
            .sortedWith(compareByDescending<ProjectInfo> { it.pinned }.thenByDescending { it.modified })
    }

    fun chatsFor(path: String): List<ChatMeta> = store.list().filter { it.project == path }

    fun togglePinProject(path: String) {
        val s = settings.pinnedProjects
        settings.pinnedProjects = if (path in s) s - path else s + path
        version++
    }

    fun toggleArchiveProject(path: String) {
        val s = settings.archivedProjects
        settings.archivedProjects = if (path in s) s - path else s + path
        version++
    }

    private fun swapPath(old: String, new: String?) {
        settings.recentProjects = settings.recentProjects.mapNotNull { if (it == old) new else it }
        settings.pinnedProjects = settings.pinnedProjects.mapNotNull { if (it == old) new else it }.toSet()
        settings.archivedProjects = settings.archivedProjects.mapNotNull { if (it == old) new else it }.toSet()
        if (project == old) {
            project = new ?: ""
            termCwd = project
            settings.project = project
        }
    }

    fun renameProject(path: String, name: String): String? {
        val clean = name.trim().replace(Regex("[^A-Za-z0-9._ -]"), "").trim()
        if (clean.isEmpty()) return "Type a project name."
        val src = File(path)
        val dst = File(src.parentFile, clean)
        if (dst.exists()) return "A project with that name already exists."
        if (!src.renameTo(dst)) return "Could not rename the folder."
        swapPath(path, dst.path)
        version++
        return null
    }

    fun duplicateProject(path: String): String? {
        val src = File(path)
        var n = 1
        var dst = File(src.parentFile, src.name + " copy")
        while (dst.exists()) dst = File(src.parentFile, src.name + " copy " + (++n))
        return try {
            src.copyRecursively(dst)
            version++
            null
        } catch (e: Exception) {
            "Could not copy: ${e.message}"
        }
    }

    fun deleteProject(path: String): String? {
        return try {
            if (!File(path).deleteRecursively()) "Some files could not be deleted."
            else {
                swapPath(path, null)
                version++
                null
            }
        } catch (e: Exception) {
            "Could not delete: ${e.message}"
        }
    }

    /** Creates a project folder; the goal is saved in CODEO.md so the agent always reads it. */
    fun createProject(name: String, goal: String, template: Template?): String? {
        val err = newProject(name, template)
        if (err != null) return err
        if (goal.isNotBlank()) try {
            File(project, "CODEO.md").writeText("# ${File(project).name}\n\n${goal.trim()}\n")
        } catch (e: Exception) {
        }
        version++
        return null
    }

    /** Opens a web page in the Web preview screen. */
    fun openSite(url: String) {
        siteUrl = url
        wantSite = true
    }
    var wantSite by mutableStateOf(false)

    /** Opens (and creates, if needed) the project's CODEO.md in the editor. */
    fun openNotes() {
        if (project.isEmpty()) { notice = "Pick a project folder first."; showProjects = true; return }
        val f = File(project, "CODEO.md")
        if (!f.exists()) try { f.writeText("# Project notes\n\nWhat this project is, how to run it, decisions made.\n") } catch (e: Exception) { notice = "Could not create CODEO.md: ${e.message}"; return }
        editTarget = f
        wantFiles = true
    }

    // compare two models
    var cmpA by mutableStateOf("")
    var cmpB by mutableStateOf("")
    var cmpRunning by mutableStateOf(false)
    var preparing by mutableStateOf<String?>(null)

    // usage (estimates: about 4 characters per token; the engine's own marks add up in usageIn/usageOut)
    var usageIn by mutableStateOf(0)
    var usageOut by mutableStateOf(0)
    var turns by mutableStateOf(0)

    // terminal and build log
    val term = mutableStateListOf<TermLine>()
    var termRunning by mutableStateOf(false)
    var termCwd by mutableStateOf(project)
    val history = ArrayList<String>()
    private var termId = 1L

    // ---- updates
    var update by mutableStateOf<Updater.Info?>(null)
    /** "", checking, uptodate, downloading, installing, failed */
    var updateState by mutableStateOf("")
    var updateProgress by mutableStateOf(0)

    /** Looks for a newer release. With [auto] it also downloads and installs it when allowed. */
    fun checkUpdate(auto: Boolean = false) {
        if (updateState == "checking" || updateState == "downloading" || updateState == "installing") return
        updateState = "checking"
        viewModelScope.launch(Dispatchers.IO) {
            val info = Updater.check(getApplication())
            settings.lastUpdateCheck = System.currentTimeMillis()
            main.post {
                update = info
                updateState = if (info == null) "uptodate" else ""
                if (info != null && auto && Updater.canInstall(getApplication())) installUpdate()
            }
        }
    }

    fun installUpdate() {
        val info = update ?: return
        if (updateState == "downloading" || updateState == "installing") return
        if (!Updater.canInstall(getApplication())) { Updater.askPermission(getApplication()); return }
        updateState = "downloading"
        updateProgress = 0
        viewModelScope.launch(Dispatchers.IO) {
            val f = Updater.download(getApplication(), info) { p -> main.post { updateProgress = p } }
            main.post {
                if (f == null) { updateState = "failed"; Updater.lastResult = "Download failed. Check your connection." }
                else { updateState = "installing"; if (!Updater.install(getApplication(), f)) updateState = "failed" }
            }
        }
    }

    init {
        if (System.currentTimeMillis() - settings.lastUpdateCheck > 6 * 3600_000L) checkUpdate(auto = settings.autoUpdate)
    }

    val currentChatId: String get() = chatId
    private var chatId = store.newId()

    /** The model pinned to this chat, or empty when it uses the default one. */
    var chatModelName by mutableStateOf("")
        private set
    val activeModel: String get() = chatModelName.ifEmpty { settings.model }
    private fun syncChatModel() { chatModelName = settings.chatModel(chatId) }
    fun setChatModel(m: String) { settings.setChatModel(chatId, m); syncChatModel() }
    private var title = ""
    private val lines = ArrayList<ChatLine>()
    private val folder = Folder()
    private var buf = ""
    private val lastChat = HashMap<Mode, String>()

    val projectsRoot: File get() = File(Environment.getExternalStorageDirectory(), "Codeo/Projects")

    private fun persist() {
        if (!settings.privacy && !incognito) store.save(chatId, title, lines, if (mode == Mode.CODE) project else "")
    }

    // ---- app lock
    var locked by mutableStateOf(settings.lockMode != "off")
    private var stoppedAt = 0L

    fun unlock() {
        locked = false
    }

    fun onStopped() {
        foreground = false
        stoppedAt = android.os.SystemClock.elapsedRealtime()
        if ((settings.privacy || incognito) && !running && !termRunning) viewModelScope.launch(Dispatchers.IO) { engine.wipeSessions() }
    }

    fun onStarted() {
        foreground = true
        if (settings.lockMode != "off" && !locked && android.os.SystemClock.elapsedRealtime() - stoppedAt >= settings.lockAfter * 1000L) locked = true
    }

    fun setSecurity(block: Settings.() -> Unit) {
        settings.block()
        refresh()
    }

    /** What a message would reveal: secret kinds found, plus the attached files that will be read. */
    class SendCheck(val secrets: List<String>, val files: List<File>)

    fun checkSend(text: String): SendCheck {
        val secrets = if (settings.scanSecrets) (Secrets.scan(text) + files.flatMap { Secrets.scanFile(it) }).distinct() else emptyList()
        return SendCheck(secrets, if (settings.confirmFiles) files.toList() else emptyList())
    }

    private fun snapshot() = UiSettings(settings.provider, settings.endpoint, settings.model, settings.apiKey.isNotEmpty(), settings.perm, settings.thinking, settings.needsKey, settings.welcomed, settings.theme, settings.accent, settings.fontScale, settings.speak, settings.notify, settings.lockMode, settings.lockAfter, settings.secure, settings.privacy, settings.confirmFiles, settings.scanSecrets, settings.useMemory, settings.userName, settings.fontStyle, settings.haptics, settings.defaultTab)

    fun refresh() {
        ui = snapshot()
    }

    /** Brings the visible list in line with the folder by changing only what differs, so the chat list does not rebuild on every update. */
    private fun show() {
        val src = folder.items
        while (items.size > src.size) items.removeAt(items.size - 1)
        for (i in src.indices) {
            if (i < items.size) { if (items[i] !== src[i]) items[i] = src[i] } else items.add(src[i])
        }
    }

    // ------------------------------------------------------------------ modes and projects

    fun switchMode(m: Mode) {
        if (m == mode) return
        val chatty = { x: Mode -> x == Mode.CHAT || x == Mode.CODE }
        if (chatty(mode) && chatty(m)) {
            persist()
            lastChat[mode] = chatId
            val back = lastChat[m]
            clearChat()
            if (back != null) {
                chatId = back
                syncChatModel()
                store.load(back)?.let { (t, ls) ->
                    title = t
                    lines.addAll(ls)
                    folder.restore(ls)
                    show()
                }
            }
        }
        mode = m
        settings.mode = m
    }

    fun selectProject(path: String) {
        project = path
        termCwd = path
        settings.project = path
        settings.recentProjects = (listOf(path) + settings.recentProjects.filter { it != path })
    }

    fun newProject(name: String, template: Template? = null): String? {
        val clean = name.trim().replace(Regex("[^A-Za-z0-9._ -]"), "").trim()
        if (clean.isEmpty()) return "Type a project name (letters, numbers, - and _)."
        val d = File(projectsRoot, clean)
        return try {
            d.mkdirs()
            if (template != null) Templates.create(template, d)
            selectProject(d.path)
            null
        } catch (e: Exception) {
            "Could not create the folder: ${e.message}"
        }
    }

    /** Memory and the project's CODEO.md, added in front of what you type. */
    private fun preamble(proj: String): String {
        val parts = ArrayList<String>()
        when (settings.style) {
            "Concise" -> parts.add("Response style: be concise. Short answers, no filler.")
            "Explanatory" -> parts.add("Response style: explain step by step with reasons and examples.")
            "Formal" -> parts.add("Response style: formal, precise, professional tone.")
            "Learning" -> parts.add("Response style: act as a patient teacher. Guide the user with questions and hints before giving full answers.")
        }
        if (settings.customInstructions.isNotBlank()) parts.add("Always follow these instructions from the user:\n" + settings.customInstructions.trim().take(2000))
        if (!settings.useMemory) return if (parts.isEmpty()) "" else "[Background, not a request]\n" + parts.joinToString("\n\n") + "\n[End of background]\n\n"
        if (settings.memory.isNotBlank()) parts.add("About the user:\n" + settings.memory.trim().take(2000))
        if (proj.isNotEmpty()) {
            val f = File(proj, "CODEO.md")
            if (f.isFile) try { parts.add("Project notes (CODEO.md):\n" + f.readText().take(4000)) } catch (e: Exception) { }
            val kd = File(proj, "knowledge")
            if (kd.isDirectory) {
                var left = 12000
                kd.listFiles()?.filter { it.isFile }?.sortedBy { it.name }?.forEach { k ->
                    if (left > 0) try {
                        val txt = k.readText().take(left)
                        left -= txt.length
                        parts.add("Project knowledge file ${k.name}:\n$txt")
                    } catch (e: Exception) { }
                }
            }
        }
        return if (parts.isEmpty()) "" else "[Background, not a request]\n" + parts.joinToString("\n\n") + "\n[End of background]\n\n"
    }

    /** Asks the same question to two models, one after the other, in chat mode with no history. */
    /** One answer card of "Ask all my models". */
    class Multi(val name: String, val model: String) {
        var text by mutableStateOf("")
        var done by mutableStateOf(false)
        var error by mutableStateOf("")
    }
    val multi = mutableStateListOf<Multi>()
    val multiRunning: Boolean get() = multi.any { !it.done }

    /** Sends one question to every saved model at the same time (up to 5). */
    fun askAll(q: String) {
        if (q.isBlank() || multiRunning) return
        val list = settings.profiles().take(ModelKit.MAX)
        if (list.isEmpty()) { notice = "Add models first (Settings > My models)."; return }
        multi.clear()
        list.forEach { pr ->
            val m = Multi(pr.name, pr.model)
            multi.add(m)
            viewModelScope.launch(Dispatchers.IO) {
                val sb = StringBuilder()
                val err = DirectChat.stream(pr.endpoint, settings.keyFor(pr), pr.model, settings.customInstructions.take(1000), listOf("user" to q.trim()), emptyList(), { }, { d ->
                    sb.append(d)
                    val t = sb.toString()
                    main.post { m.text = t }
                })
                main.post { if (err != null) m.error = err + KeyKit.mismatch(pr.endpoint, settings.keyFor(pr)); m.done = true }
            }
        }
    }

    /** Copies one card's answer into a new chat so the conversation can continue with that model. */
    fun continueWith(m: Multi) {
        val pr = settings.profiles().firstOrNull { it.model == m.model } ?: return
        settings.useProfile(pr.name)
        refresh()
        notice = "Now using ${pr.name}."
    }

    fun compare(q: String, a: String, b: String) {
        if (cmpRunning || q.isBlank()) return
        if (settings.needsKey) { notice = "Add your API key first (Settings > Model)."; return }
        cmpRunning = true
        cmpA = ""
        cmpB = ""
        viewModelScope.launch(Dispatchers.IO) {
            var err: String? = null
            for ((i, m) in listOf(a, b).withIndex()) {
                val sb = StringBuilder()
                err = DirectChat.stream(settings.endpoint, settings.apiKey, m, "", listOf("user" to q.trim()), emptyList(), { }, { d ->
                    sb.append(d)
                    val t = sb.toString()
                    main.post { if (i == 0) cmpA = t else cmpB = t }
                })
                if (err != null) break
            }
            main.post {
                cmpRunning = false
                if (err != null) notice = err
            }
        }
    }

    // ------------------------------------------------------------------ engine readiness (no setup screen)

    /** Makes sure Termux can run jobs: asks for file access, and sets the engine up the first time. Returns an error text or null. */
    private fun ensureReady(): String? {
        if (!engine.termuxInstalled()) return Engine.NOT_INSTALLED
        if (!engine.hasAllFiles()) {
            main.post {
                val c = getApplication<Application>()
                val i = if (Build.VERSION.SDK_INT >= 30) Intent(AndroidSettings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION, Uri.parse("package:${c.packageName}"))
                else Intent(AndroidSettings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:${c.packageName}"))
                i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                c.startActivity(i)
            }
            return "Codeo needs \"All files access\" to share files with Termux. Allow it, come back and send again."
        }
        if (engine.termuxReady()) return null
        main.post { preparing = "Setting up the engine (first time only, a few minutes)..." }
        val err = engine.autoSetup { s -> main.post { preparing = "Setting up: $s" } }
        main.post { preparing = null }
        return err
    }

    // ------------------------------------------------------------------ chat and code

    // Streaming arrives token by token; it is gathered and applied at most about 25 times a second.
    private val pending = StringBuilder()
    private var flushQueued = false

    private fun onChunk(chunk: String) {
        synchronized(pending) {
            pending.append(chunk)
            if (flushQueued) return
            flushQueued = true
        }
        main.postDelayed({ flushChunks() }, 40)
    }

    private fun flushChunks() {
        val c = synchronized(pending) {
            flushQueued = false
            pending.toString().also { pending.setLength(0) }
        }
        if (c.isNotEmpty()) applyChunk(c)
    }

    private fun applyChunk(chunk: String) {
        val (done, rest) = takeLines(buf + chunk)
        buf = rest
        for (l in done) {
            if (l.startsWith("\u0005")) {
                val m = Regex("\u0005(\\d+) (\\d+)").find(l)
                if (m != null) {
                    usageIn += m.groupValues[1].toInt()
                    usageOut += m.groupValues[2].toInt()
                    settings.addUsage(activeModel, m.groupValues[1].toInt(), m.groupValues[2].toInt())
                }
                continue
            }
            folder.push(l)
            if (l.isNotBlank()) lines.add(ChatLine(lineCode(classify(l)), l))
        }
        show()
    }

    fun send(text: String) {
        val t = text.trim()
        if (t.isEmpty() || running) return
        if (settings.needsKey) {
            notice = "Add your API key first (Settings > Model)."
            return
        }
        if (mode == Mode.CODE && project.isEmpty()) {
            notice = "Pick a project folder first."
            showProjects = true
            return
        }
        if (title.isEmpty()) title = t.lineSequence().first().take(48)
        folder.items.add(newItem(Kind.USER, t))
        lines.add(ChatLine(0, t))
        show()
        running = true
        turns++
        val attached = files.toList()
        files.clear()
        val id = chatId
        val m = mode
        val proj = project
        val hist = lines.filter { it.k == 0 || it.k == 1 }.map { (if (it.k == 0) "user" else "assistant") to it.t }
        val sys0 = preamble(chatProject)
        val web = webSearch && m == Mode.CHAT
        val showThink = settings.thinking
        viewModelScope.launch(Dispatchers.IO) {
            val err = try {
                if (m == Mode.CHAT) {
                    var sys = sys0
                    var hits = emptyList<WebSearch.Hit>()
                    if (web && research) {
                        onChunk("\u25CF Planning the research\n")
                        val plan = StringBuilder()
                        DirectChat.stream(settings.endpoint, settings.apiKey, activeModel, "Reply with only 3 short, different web search queries for researching the user's question, one per line, no numbering.", listOf("user" to t), emptyList(), { }, { d -> plan.append(d) })
                        val qs = plan.lines().map { it.trim().trim('-', '*', '"').trim() }.filter { it.length > 3 }.take(3).ifEmpty { listOf(t) }
                        val seen = HashSet<String>()
                        val all = ArrayList<WebSearch.Hit>()
                        for (q in qs) {
                            onChunk("\u25CF Searching: " + q.take(60) + "\n")
                            WebSearch.run(q, settings.searxUrl, 4).forEach { h -> if (seen.add(h.url)) all.add(h) }
                        }
                        hits = all.take(8)
                        onChunk("\u25CF Reading sources\n")
                        val pages = hits.take(3).mapNotNull { h -> WebSearch.read(h.url, settings.githubToken)?.take(2500)?.let { h.url to it } }
                        if (hits.isNotEmpty()) sys += "\n\nResearch sources. Write a thorough, well structured report and cite as [1], [2]:\n" + WebSearch.context(hits) +
                            (if (pages.isEmpty()) "" else "\n\nPage excerpts:\n" + pages.joinToString("\n\n") { (u, c) -> "--- $u ---\n$c" })
                    } else if (web) {
                        onChunk("\u25CF Searching the web\n")
                        hits = WebSearch.run(t, settings.searxUrl)
                        if (hits.isNotEmpty()) sys += "\n\nWeb search results. Use them when they help and cite them as [1], [2]:\n" + WebSearch.context(hits)
                    }
                    val links = WebSearch.links(t)
                    if (links.isNotEmpty()) {
                        onChunk("\u25CF Reading " + links.size + " link" + (if (links.size > 1) "s" else "") + "\n")
                        val pages = links.mapNotNull { u -> WebSearch.read(u, settings.githubToken)?.let { u to it } }
                        if (pages.isNotEmpty()) sys += "\n\nContents of links the user pasted:\n" + pages.joinToString("\n\n") { (u, c) -> "--- $u ---\n$c" }
                    }
                    val th = StringBuilder()
                    fun flush() {
                        if (th.isNotBlank() && showThink) onChunk("~ " + th.toString().replace(Regex("\\s+"), " ").trim() + "\n")
                        th.setLength(0)
                    }
                    val e = DirectChat.stream(settings.endpoint, settings.apiKey, activeModel, sys, hist, attached, { p -> th.append(p) }, { d -> flush(); onChunk(d) })
                    flush()
                    if (e == null && hits.isNotEmpty()) onChunk("\n\n### Sources\n" + hits.mapIndexed { i, h -> "${i + 1}. [${h.title.take(70)}](${h.url})" }.joinToString("\n") + "\n")
                    e
                }
                else ensureReady() ?: engine.run(settings, if (m == Mode.TERMINAL || m == Mode.BUILD) t else preamble(proj) + t, attached, id, { c -> onChunk(c) }, { tool, what, preview -> main.post { ask = Ask(tool, what, preview) } }, m, proj, modelOverride = chatModelName.ifEmpty { null })
            } catch (e: Exception) {
                e.message ?: e.toString()
            }
            main.post {
                flushChunks()
                if (buf.isNotBlank()) {
                    folder.push(buf)
                    lines.add(ChatLine(1, buf.trim()))
                }
                buf = ""
                limit = if (err != null && Regex("429|rate.?limit|quota|too many requests|exceeded", RegexOption.IGNORE_CASE).containsMatchIn(err)) err.take(200) else null
                if (err != null) {
                    val shown = err + (if (m == Mode.CHAT && Regex("401|403").containsMatchIn(err)) KeyKit.mismatch(settings.endpoint, settings.apiKey) else "")
                    folder.items.add(newItem(Kind.ERROR, shown))
                    lines.add(ChatLine(6, shown))
                }
                // chat mode has no usage marks from the engine: estimate from the text
                if (m == Mode.CHAT) {
                    val tin = t.length / 4
                    val tout = (lines.lastOrNull { it.k == 1 }?.t?.length ?: 0) / 4
                    usageIn += tin
                    usageOut += tout
                    settings.addUsage(activeModel, tin, tout)
                }
                show()
                running = false
                ask = null
                persist()
                val answer = folder.items.lastOrNull { it.kind == Kind.TEXT }?.text.orEmpty()
                if (err == null && (settings.speak || speakNext) && answer.isNotBlank() && foreground) speaker.speak(answer)
                speakNext = false
                if (settings.driveAuto && settings.driveConnected && settings.drivePass.isNotEmpty() && !settings.privacy && !incognito) {
                    viewModelScope.launch(Dispatchers.IO) { DriveSync.backup(getApplication(), settings) }
                }
                if (settings.notify && !foreground) Notifier.done(getApplication<Application>(), title.ifBlank { "Codeo" }, err ?: answer.ifBlank { "Your task is done." }, err == null, paused = err == null && answer.contains("step limit reached"))
            }
        }
    }

    fun answer(v: String) {
        ask = null
        viewModelScope.launch(Dispatchers.IO) { engine.answer(v) }
    }

    fun cancel() {
        speaker.stop()
        DirectChat.cancelled = true
        viewModelScope.launch(Dispatchers.IO) { engine.cancel() }
        // a pending question counts as "no"
        if (ask != null) answer("n")
    }

    val hasChat: Boolean get() = lines.isNotEmpty()
    val chatTitle: String get() = title

    var webSearch by mutableStateOf(settings.webSearch)
        private set

    var research by mutableStateOf(settings.research)
    fun toggleResearch() {
        research = !research
        settings.research = research
        if (research && !webSearch) toggleWebSearch()
    }

    /** Takes the user message with this text (and everything after it) back into the message box. */
    /** Keeps the chat as it is now as a separate saved chat before it is cut back, so no version is lost. */
    private fun saveBranch() {
        if (settings.privacy || incognito || lines.size < 2) return
        store.save(store.newId(), (title.ifEmpty { "Chat" }).take(60) + " (earlier version)", lines.toList(), "")
        version++
    }

    fun editFrom(text: String) {
        if (running) return
        val i = lines.indexOfLast { it.k == 0 && it.t == text }
        if (i < 0) return
        saveBranch()
        while (lines.size > i) lines.removeAt(lines.size - 1)
        folder.restore(lines)
        show()
        draft = text
    }

    fun toggleWebSearch() {
        webSearch = !webSearch
        settings.webSearch = webSearch
    }

    /** Drops the last answer and asks again. */
    fun retry() {
        if (running) return
        val i = lines.indexOfLast { it.k == 0 }
        if (i < 0) return
        saveBranch()
        val q = lines[i].t
        while (lines.size > i) lines.removeAt(lines.size - 1)
        folder.restore(lines)
        show()
        send(q)
    }

    /** Takes the last message back into the message box so you can change it. */
    fun editLast() {
        if (running) return
        val i = lines.indexOfLast { it.k == 0 }
        if (i < 0) return
        val q = lines[i].t
        while (lines.size > i) lines.removeAt(lines.size - 1)
        folder.restore(lines)
        show()
        draft = q
    }

    /** The whole chat as Markdown. */
    fun chatMarkdown(): String = buildString {
        appendLine("# ${title.ifEmpty { "Codeo chat" }}")
        appendLine()
        for (l in lines) when (l.k) {
            0 -> appendLine("**You:** ${l.t}\n")
            1 -> appendLine(l.t)
            else -> appendLine("> ${l.t}")
        }
    }

    fun addFile(uri: Uri) {
        viewModelScope.launch(Dispatchers.IO) {
            try {
                val f = FileShare.copyToDir(getApplication(), uri, if (mode == Mode.CHAT) File(getApplication<Application>().cacheDir, "in") else File(engine.runDir, "in"))
                main.post { files.add(f) }
            } catch (e: Exception) {
                main.post { notice = "Could not attach the file: ${e.message}." }
            }
        }
    }

    private fun clearChat() {
        chatProject = ""
        chatId = store.newId()
        syncChatModel()
        title = ""
        lines.clear()
        folder.items.clear()
        buf = ""
        files.clear()
        items.clear()
        usageIn = 0
        usageOut = 0
        turns = 0
    }

    fun newChat() {
        persist()
        incognito = false
        clearChat()
        viewModelScope.launch(Dispatchers.IO) { engine.resetAsk() }
    }

    fun chats(): List<ChatMeta> = store.list()

    /** Rough size of this chat in tokens (about 4 characters each). */
    fun chatTokens(): Int = lines.sumOf { it.t.length } / 4

    fun loadChat(id: String) {
        val (t, ls) = store.load(id) ?: return
        persist()
        chatId = id
        syncChatModel()
        title = t
        lines.clear()
        lines.addAll(ls)
        folder.restore(ls)
        show()
    }

    fun setPerm(p: Perm) {
        settings.perm = p
        refresh()
    }

    fun setModel(provider: String?, model: String) {
        if (provider != null && provider != settings.provider) settings.chooseProvider(provider)
        settings.model = model
        refresh()
    }

    fun setAccent(name: String) {
        settings.accent = name
        Accents.set(name)
        refresh()
    }

    fun setFontScale(f: Float) {
        settings.fontScale = f
        refresh()
    }

    fun setSpeak(on: Boolean) {
        settings.speak = on
        if (!on) speaker.stop()
        refresh()
    }

    fun setNotify(on: Boolean) {
        settings.notify = on
        refresh()
    }

    /** Copies picked files into the project's knowledge folder. */
    fun addKnowledge(path: String, uris: List<Uri>) {
        viewModelScope.launch(Dispatchers.IO) {
            val d = File(path, "knowledge").apply { mkdirs() }
            var n = 0
            uris.forEach { u -> try { FileShare.copyToDir(getApplication(), u, d); n++ } catch (e: Exception) { } }
            main.post { notice = if (n == uris.size) "Added $n knowledge file${if (n == 1) "" else "s"}." else "Added $n of ${uris.size} files."; version++ }
        }
    }

    fun knowledgeFiles(path: String): List<String> = File(path, "knowledge").listFiles()?.filter { it.isFile }?.map { it.name }?.sorted().orEmpty()

    fun readAloud(text: String) { speaker.onDone = null; speaker.stop(); speaker.speak(text) }

    /** Speaks [text] and calls [done] on the main thread when it ends. */
    fun speakThen(text: String, done: () -> Unit) {
        speaker.stop()
        speaker.onDone = { speaker.onDone = null; done() }
        speaker.speak(text)
    }

    val isSpeaking: Boolean get() = speaker.speaking

    fun stopSpeaking() { speaker.onDone = null; speaker.stop() }

    fun exportMarkdown(): String = Export.markdown(title, lines)
    fun exportTitle(): String = title

    fun setTheme(t: String) {
        settings.theme = t
        refresh()
    }

    // ------------------------------------------------------------------ terminal and build

    private fun termAdd(text: String, kind: Int) {
        term.add(TermLine(termId++, text, kind))
        if (term.size > 1500) repeat(300) { term.removeAt(0) }
    }

    fun clearTerm() = term.clear()

    /** Runs one shell command in the current folder; output streams into [term]. */
    fun runShell(cmd: String) {
        val c = cmd.trim()
        if (c.isEmpty() || termRunning) return
        if (history.lastOrNull() != c) history.add(c)
        termAdd(c, 0)
        termRunning = true
        val cwd = termCwd.ifEmpty { project.ifEmpty { engine.workDir.path } }
        viewModelScope.launch(Dispatchers.IO) {
            val err = ensureReady()
            if (err != null) {
                main.post {
                    termAdd(err, 2)
                    termRunning = false
                }
                return@launch
            }
            val pending = StringBuilder()
            val e = try {
                engine.run(settings, "", emptyList(), "term", { chunk ->
                    main.post {
                        pending.append(BuildTools.clean(chunk))
                        val parts = pending.toString().split("\n")
                        pending.setLength(0)
                        pending.append(parts.last())
                        parts.dropLast(1).forEach { termAdd(it, 1) }
                    }
                }, { _, _, _ -> }, Mode.TERMINAL, "", shell = c, shellCwd = cwd)
            } catch (x: Exception) {
                x.message ?: x.toString()
            }
            val code = engine.lastExit()
            val cd = engine.lastCwd()
            main.post {
                if (pending.isNotEmpty()) termAdd(pending.toString(), 1)
                if (e != null) termAdd(e, 2)
                else if (code != null && code != 0) termAdd("exit $code", 2)
                if (cd != null) termCwd = cd
                termRunning = false
                if (settings.notify && !foreground) Notifier.done(getApplication<Application>(), if (code == 0) "Command finished" else "Command failed", c.take(100))
            }
        }
    }

    fun stopShell() {
        viewModelScope.launch(Dispatchers.IO) { engine.cancel() }
    }
}
