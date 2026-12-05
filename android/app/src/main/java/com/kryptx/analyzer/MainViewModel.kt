package com.kryptx.analyzer

import android.app.Application
import android.net.Uri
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

data class Ask(val tool: String, val what: String)

/** What the settings screens show; replaced as a whole when something changes so Compose redraws. */
data class UiSettings(val provider: String, val endpoint: String, val model: String, val apiKeySet: Boolean, val perm: Perm, val thinking: Boolean, val needsKey: Boolean, val welcomed: Boolean)

class MainViewModel(app: Application) : AndroidViewModel(app) {
    val settings = Settings(app)
    val engine = Engine(app)
    private val store = ChatStore(app)
    private val main = Handler(Looper.getMainLooper())

    val items = mutableStateListOf<Item>()
    val files = mutableStateListOf<File>()
    var running by mutableStateOf(false)
    var ask by mutableStateOf<Ask?>(null)
    var notice by mutableStateOf<String?>(null)
    var ui by mutableStateOf(snapshot())

    private var chatId = store.newId()
    private var title = ""
    private val lines = ArrayList<ChatLine>()
    private val folder = Folder()
    private var buf = ""

    private fun snapshot() = UiSettings(settings.provider, settings.endpoint, settings.model, settings.apiKey.isNotEmpty(), settings.perm, settings.thinking, settings.needsKey, settings.welcomed)

    fun refresh() {
        ui = snapshot()
    }

    private fun show() {
        items.clear()
        items.addAll(folder.items)
    }

    private fun onChunk(chunk: String) = main.post {
        val (done, rest) = takeLines(buf + chunk)
        buf = rest
        for (l in done) {
            folder.push(l)
            if (l.isNotBlank()) lines.add(ChatLine(lineCode(classify(l)), l))
        }
        show()
    }

    fun send(text: String) {
        val t = text.trim()
        if (t.isEmpty() || running) return
        if (settings.needsKey) {
            notice = "Add your API key first (Settings)."
            return
        }
        if (title.isEmpty()) title = t.lineSequence().first().take(48)
        folder.items.add(newItem(Kind.USER, t))
        lines.add(ChatLine(0, t))
        show()
        running = true
        val attached = files.toList()
        files.clear()
        val id = chatId
        viewModelScope.launch(Dispatchers.IO) {
            val err = try {
                engine.run(settings, t, attached, id, { c -> onChunk(c) }, { tool, what -> main.post { ask = Ask(tool, what) } })
            } catch (e: Exception) {
                e.message ?: e.toString()
            }
            main.post {
                if (buf.isNotBlank()) {
                    folder.push(buf)
                    lines.add(ChatLine(1, buf.trim()))
                }
                buf = ""
                if (err != null) {
                    folder.items.add(newItem(Kind.ERROR, err))
                    lines.add(ChatLine(6, err))
                }
                show()
                running = false
                ask = null
                store.save(chatId, title, lines)
            }
        }
    }

    fun answer(v: String) {
        ask = null
        viewModelScope.launch(Dispatchers.IO) { engine.answer(v) }
    }

    fun cancel() {
        viewModelScope.launch(Dispatchers.IO) { engine.cancel() }
        // a pending question counts as "no"
        if (ask != null) answer("n")
    }

    fun addFile(uri: Uri) {
        viewModelScope.launch(Dispatchers.IO) {
            try {
                val f = FileShare.copyToDir(getApplication(), uri, File(engine.runDir, "in"))
                main.post { files.add(f) }
            } catch (e: Exception) {
                main.post { notice = "Could not attach the file: ${e.message}. Kryptx needs All files access (Settings > Termux)." }
            }
        }
    }

    fun newChat() {
        store.save(chatId, title, lines)
        chatId = store.newId()
        title = ""
        lines.clear()
        folder.items.clear()
        buf = ""
        files.clear()
        items.clear()
        viewModelScope.launch(Dispatchers.IO) { engine.resetAsk() }
    }

    fun chats(): List<ChatMeta> = store.list()

    fun loadChat(id: String) {
        val (t, ls) = store.load(id) ?: return
        store.save(chatId, title, lines)
        chatId = id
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
}
