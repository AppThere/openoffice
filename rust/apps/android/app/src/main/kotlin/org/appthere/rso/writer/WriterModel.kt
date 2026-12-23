package org.appthere.rso.writer

import android.app.Application
import android.net.Uri
import android.provider.OpenableColumns
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.receiveAsFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.appthere.rso.ffi.Document
import org.appthere.rso.ffi.FieldValue
import org.appthere.rso.ffi.FormSpec
import org.appthere.rso.ffi.RsoException
import org.appthere.rso.shell.SaveChoice
import org.appthere.rso.shell.ShellHost
import org.appthere.rso.shell.ShellState
import org.appthere.rso.shell.WriterSession
import java.io.File
import java.util.UUID

/** A dialog the screen shows; answering it completes [answer]. */
sealed interface Pending {
    data class Form(val form: FormSpec, val values: List<FieldValue>, val answer: CompletableDeferred<List<FieldValue>?>) : Pending
    data class AskToSave(val title: String, val answer: CompletableDeferred<SaveChoice>) : Pending
    data class Report(val title: String, val text: String, val answer: CompletableDeferred<Unit>) : Pending
    data object About : Pending
}

/** What the screen has the system do: pickers, and finishing the activity. */
sealed interface SystemAsk {
    data object Open : SystemAsk
    data class Create(val name: String, val mime: String, val answer: CompletableDeferred<Uri?>) : SystemAsk
    data object Finish : SystemAsk
}

/**
 * The one document this screen shows, and the host its session asks for dialogs and files.
 * Android hands out documents as content URIs, so the document is a copy in the app's cache,
 * written back to its URI after a save.
 */
class WriterModel(app: Application) : AndroidViewModel(app), ShellHost {
    var session: WriterSession by mutableStateOf(WriterSession(Document.newText(), this))
        private set
    var state: ShellState by mutableStateOf(session.state)
        private set
    var editing by mutableStateOf(false)
    var fullScreen by mutableStateOf(false)
    var statusBar by mutableStateOf(true)
    var pending: Pending? by mutableStateOf(null)
        private set
    val messages = Channel<String>(Channel.BUFFERED)
    private val asks = Channel<SystemAsk>(Channel.BUFFERED)
    val systemAsks = asks.receiveAsFlow()

    /** Where the open document came from, to write back to on save. */
    private var source: Uri? = null
    private var copy: File? = null
    /** A save dialog's choice, to copy the saved file to once it's written. */
    private var export: Pair<File, Uri>? = null

    private val cache get() = File(getApplication<Application>().cacheDir, "documents").apply { mkdirs() }

    fun invoke(command: String) {
        viewModelScope.launch {
            val done = session.invoke(command)
            finishExport()
            if (done && command == "writer.file.save" && export == null) writeBack()
        }
    }

    /** Opens a document from a picker or another app. */
    fun open(uri: Uri) {
        viewModelScope.launch {
            if (!session.canClose()) return@launch
            val app = getApplication<Application>()
            val name = displayName(uri) ?: "Document.odt"
            val file = File(File(cache, UUID.randomUUID().toString()).apply { mkdirs() }, name)
            try {
                withContext(Dispatchers.IO) {
                    app.contentResolver.openInputStream(uri)!!.use { input -> file.outputStream().use { input.copyTo(it) } }
                }
                replace(Document.open(file.path))
                source = uri
                copy = file
                editing = false
            } catch (e: Exception) {
                showMessage(WriterSession.describe(e))
            }
        }
    }

    private fun replace(document: Document) {
        val old = session
        session = WriterSession(document, this)
        state = session.state
        old.close()
    }

    private fun displayName(uri: Uri): String? =
        getApplication<Application>().contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
            ?.use { c -> if (c.moveToFirst()) c.getString(0) else null }

    private suspend fun writeBack() {
        val uri = source ?: return
        val file = copy ?: return
        try {
            withContext(Dispatchers.IO) {
                getApplication<Application>().contentResolver.openOutputStream(uri, "wt")!!.use { out ->
                    file.inputStream().use { it.copyTo(out) }
                }
            }
        } catch (e: Exception) {
            showMessage("Couldn't write back to the original file: ${e.message}")
        }
    }

    private suspend fun finishExport() {
        val (file, uri) = export ?: return
        export = null
        if (!file.exists()) return
        try {
            withContext(Dispatchers.IO) {
                getApplication<Application>().contentResolver.openOutputStream(uri, "wt")!!.use { out ->
                    file.inputStream().use { it.copyTo(out) }
                }
            }
        } catch (e: Exception) {
            showMessage("Couldn't save there: ${e.message}")
        }
    }

    fun answer(p: Pending.Form, values: List<FieldValue>?) = settle { p.answer.complete(values) }
    fun answer(p: Pending.AskToSave, choice: SaveChoice) = settle { p.answer.complete(choice) }
    fun answer(p: Pending.Report) = settle { p.answer.complete(Unit) }
    fun dismissAbout() = settle {}

    private fun settle(complete: () -> Unit) {
        pending = null
        complete()
    }

    private suspend fun <T> ask(make: (CompletableDeferred<T>) -> Pending): T {
        val answer = CompletableDeferred<T>()
        pending = make(answer)
        return answer.await()
    }

    override suspend fun showForm(form: FormSpec, values: List<FieldValue>) =
        ask<List<FieldValue>?> { Pending.Form(form, values, it) }

    override suspend fun askSavePath(suggestedName: String, pdf: Boolean): String? {
        val answer = CompletableDeferred<Uri?>()
        val mime = if (pdf) "application/pdf" else "application/vnd.oasis.opendocument.text"
        asks.send(SystemAsk.Create(suggestedName, mime, answer))
        val uri = answer.await() ?: return null
        val name = displayName(uri) ?: suggestedName
        val file = File(File(cache, UUID.randomUUID().toString()).apply { mkdirs() }, name)
        export = file to uri
        if (!pdf) {
            // Later saves go to the new file.
            source = uri
            copy = file
        }
        return file.path
    }

    override suspend fun askToSave(title: String) = ask<SaveChoice> { Pending.AskToSave(title, it) }

    override suspend fun showReport(title: String, text: String) = ask<Unit> { Pending.Report(title, text, it) }

    override fun runWindowCommand(command: String) {
        when (command) {
            "app.new" -> viewModelScope.launch {
                if (session.canClose()) {
                    replace(Document.newText())
                    source = null
                    copy = null
                }
            }
            "app.open" -> asks.trySend(SystemAsk.Open)
            "app.close", "app.quit" -> viewModelScope.launch { if (session.canClose()) asks.send(SystemAsk.Finish) }
            "app.about" -> pending = Pending.About
            "view.full_screen" -> fullScreen = !fullScreen
            "view.status_bar" -> statusBar = !statusBar
            else -> showMessage("“$command” isn't available on Android yet")
        }
    }

    override fun showMessage(text: String) {
        messages.trySend(text)
    }

    override fun refresh(state: ShellState) {
        // The listener can run on whichever thread changed the document.
        viewModelScope.launch(Dispatchers.Main) { this@WriterModel.state = state }
    }

    /** Back closes the document; true when the activity may finish. */
    suspend fun canClose() = session.canClose()

    override fun onCleared() {
        session.close()
    }

    companion object {
        fun failure(e: Throwable) = if (e is RsoException) WriterSession.describe(e) else (e.message ?: e.toString())
    }
}
