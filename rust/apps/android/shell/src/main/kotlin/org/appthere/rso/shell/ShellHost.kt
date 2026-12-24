package org.appthere.rso.shell

import org.appthere.rso.ffi.FieldValue
import org.appthere.rso.ffi.FormSpec

/** What the user chose when asked to save before closing. */
enum class SaveChoice { SAVE, DISCARD, CANCEL }

/** The screen's side of a session: its dialogs, pickers and chrome. */
interface ShellHost {
    /** Shows a form filled with these values; the values entered, or null when cancelled. */
    suspend fun showForm(form: FormSpec, values: List<FieldValue>): List<FieldValue>?

    /** Asks where to save; a path, or null when cancelled. */
    suspend fun askSavePath(suggestedName: String, pdf: Boolean): String?

    suspend fun askToSave(title: String): SaveChoice

    suspend fun showReport(title: String, text: String)

    /** A command for the app itself: new, open, close, about, full screen. */
    fun runWindowCommand(command: String)

    /** A short message that something failed. */
    fun showMessage(text: String)

    /** The document changed: update the bars, the status and the pages. */
    fun refresh(state: ShellState)
}
