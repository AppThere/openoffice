package org.appthere.rso.shell

import org.appthere.rso.ffi.BoxKind
import org.appthere.rso.ffi.Document
import org.appthere.rso.ffi.DocumentListener
import org.appthere.rso.ffi.KeyEvent
import org.appthere.rso.ffi.Outcome
import org.appthere.rso.ffi.RsoException
import org.appthere.rso.ffi.ShellAction
import org.appthere.rso.ffi.StateUpdate

/**
 * One document on one screen: carries out what the document asks of the shell (forms, save
 * paths, reports, app commands) through the host, as the GTK window's `invoke` does.
 */
class WriterSession(val document: Document, private val host: ShellHost) : AutoCloseable {
    var state: ShellState = ShellState().apply(document.state())
        private set

    /**
     * Whether [close] has run. Android can still call into a view after its activity's model is
     * cleared (the keyboard's connection closes last), so views check this before each call.
     */
    var isClosed = false
        private set

    init {
        document.setListener(object : DocumentListener {
            override fun changed(update: StateUpdate) {
                state = state.apply(update)
                host.refresh(state)
            }
        })
    }

    /** Runs a menu item or button's command; false when cancelled or failed. */
    suspend fun invoke(command: String): Boolean = carryOut(document.invoke(command))

    /** A key the screen didn't consume; a shortcut that asks first comes back to [invoke]. */
    fun key(key: KeyEvent): Outcome = document.key(key)

    fun commit(text: String): Outcome = document.commit(text)

    fun setBox(kind: BoxKind, value: String) {
        try {
            document.setBox(kind, value)
        } catch (e: RsoException) {
            host.showMessage(describe(e))
        }
    }

    private suspend fun carryOut(action: ShellAction): Boolean = when (action) {
        is ShellAction.Done -> true
        is ShellAction.ShowForm -> {
            val values = host.showForm(action.form, action.values)
            if (values == null) {
                false
            } else {
                val next = try {
                    document.submitForm(action.form.id, values)
                } catch (e: RsoException) {
                    host.showMessage(describe(e))
                    null
                }
                next != null && carryOut(next)
            }
        }
        is ShellAction.AskSavePath -> {
            val path = host.askSavePath(action.suggestedName, action.pdf)
            if (path == null) {
                false
            } else {
                try {
                    document.saveTo(action.command, action.param, path)
                    true
                } catch (e: RsoException) {
                    host.showMessage(describe(e))
                    false
                }
            }
        }
        is ShellAction.Report -> {
            host.showReport(action.title, action.text)
            true
        }
        is ShellAction.Window -> {
            host.runWindowCommand(action.command)
            true
        }
        is ShellAction.Failed -> {
            host.showMessage(action.message)
            false
        }
    }

    /** Whether the document may close: asks to save a changed one first. */
    suspend fun canClose(): Boolean {
        val status = document.status()
        if (!status.modified) return true
        return when (host.askToSave(status.title)) {
            SaveChoice.DISCARD -> true
            SaveChoice.SAVE -> invoke("writer.file.save") && !document.status().modified
            SaveChoice.CANCEL -> false
        }
    }

    override fun close() {
        if (isClosed) return
        isClosed = true
        document.setListener(null)
        document.close()
    }

    companion object {
        /** The text of a failed call, without the binding's `detail=` prefix. */
        fun describe(e: Throwable): String = when (e) {
            is RsoException.File -> e.detail
            is RsoException.Command -> e.detail
            is RsoException.Invalid -> e.detail
            else -> e.message ?: e.toString()
        }
    }
}
