package org.appthere.rso.shell

import kotlinx.coroutines.runBlocking
import org.appthere.rso.ffi.BoxKind
import org.appthere.rso.ffi.Document
import org.appthere.rso.ffi.FieldValue
import org.appthere.rso.ffi.FormSpec
import java.io.File
import java.util.UUID
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** The session carries out what the document asks of the shell; the host stands in for Compose. */
class WriterSessionTest {
    class FakeHost : ShellHost {
        var form: (FormSpec, List<FieldValue>) -> List<FieldValue>? = { _, v -> v }
        var savePath: (String, Boolean) -> String? = { _, _ -> null }
        var ask: (String) -> SaveChoice = { SaveChoice.CANCEL }
        val messages = mutableListOf<String>()
        val reports = mutableListOf<Pair<String, String>>()
        val commands = mutableListOf<String>()
        val forms = mutableListOf<FormSpec>()
        var refreshes = 0

        override suspend fun showForm(form: FormSpec, values: List<FieldValue>) = form(form, values).also { forms += form }
        override suspend fun askSavePath(suggestedName: String, pdf: Boolean) = savePath(suggestedName, pdf)
        override suspend fun askToSave(title: String) = ask(title)
        override suspend fun showReport(title: String, text: String) { reports += title to text }
        override fun runWindowCommand(command: String) { commands += command }
        override fun showMessage(text: String) { messages += text }
        override fun refresh(state: ShellState) { refreshes++ }
    }

    private fun temp(ext: String) = File(System.getProperty("java.io.tmpdir"), "rso-shell-${UUID.randomUUID()}.$ext")

    @Test
    fun typingRefreshesTheState() = runBlocking {
        val host = FakeHost()
        WriterSession(Document.newText(), host).use { s ->
            s.commit("Hello world")
            assertTrue(host.refreshes > 0)
            assertEquals(2uL, s.state.status.words)
            s.invoke("writer.format.bold")
            assertTrue(s.state.isChecked("writer.format.bold"))
        }
    }

    @Test
    fun aFormCommandAsksAndRuns() = runBlocking {
        val host = FakeHost()
        host.form = { f, v ->
            f.fields.zip(v) { field, value -> if (field.name in setOf("Columns", "Rows")) FieldValue.Number(2.0) else value }
        }
        WriterSession(Document.newText(), host).use { s ->
            assertTrue(s.invoke("writer.insert.table"))
            assertEquals("insert_table", host.forms.single().id)
            assertEquals(5, s.document.accessibleText().paragraphs.size)
        }
    }

    @Test
    fun saveAsAsksForAPathThenSaves() = runBlocking {
        val path = temp("odt")
        val host = FakeHost()
        host.savePath = { _, pdf -> if (pdf) null else path.path }
        WriterSession(Document.newText(), host).use { s ->
            s.commit("Saved")
            assertTrue(s.invoke("writer.file.save"))
            assertTrue(path.exists())
            assertFalse(s.state.status.modified)
            Document.open(path.path).use { assertEquals("Saved\n", it.accessibleText().text) }
        }
        path.delete()
        Unit
    }

    @Test
    fun reportsWindowCommandsAndMessages() = runBlocking {
        val host = FakeHost()
        WriterSession(Document.newText(), host).use { s ->
            s.commit("one two three")
            s.invoke("writer.tools.word_count")
            assertTrue(host.reports.single().second.contains("Words: 3"))
            s.invoke("app.open")
            assertEquals(listOf("app.open"), host.commands)
            s.setBox(BoxKind.FONT_SIZE, "huge")
            assertEquals(1, host.messages.size)
            s.setBox(BoxKind.FONT_SIZE, "18")
            assertEquals(18.0, s.state.boxes!!.size)
        }
    }

    @Test
    fun closingAChangedDocumentAsksFirst() = runBlocking {
        val host = FakeHost()
        WriterSession(Document.newText(), host).use { s ->
            assertTrue(s.canClose())
            s.commit("x")
            assertFalse(s.canClose())
            host.ask = { SaveChoice.DISCARD }
            assertTrue(s.canClose())
            host.ask = { SaveChoice.SAVE }
            assertFalse(s.canClose()) // the save dialog was cancelled
        }
    }

    @Test
    fun closingTwiceIsHarmlessAndMarksTheSession() {
        val s = WriterSession(Document.newText(), FakeHost())
        assertFalse(s.isClosed)
        s.close()
        s.close()
        assertTrue(s.isClosed)
    }
}
