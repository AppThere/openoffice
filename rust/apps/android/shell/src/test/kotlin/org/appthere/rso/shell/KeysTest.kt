package org.appthere.rso.shell

import org.appthere.rso.ffi.Document
import org.appthere.rso.ffi.KeyEvent
import org.appthere.rso.ffi.Outcome
import org.appthere.rso.ffi.menubar
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class KeysTest {
    @Test
    fun names() {
        mapOf(21 to "Left", 20 to "Down", 92 to "PageUp", 66 to "Enter", 67 to "Backspace", 112 to "Delete",
            61 to "Tab", 62 to "Space", 29 to "a", 54 to "z", 7 to "0", 137 to "F7", 70 to "+", 157 to "+",
            69 to "-", 72 to "]").forEach { (code, name) -> assertEquals(name, Keys.name(code), "code $code") }
        assertNull(Keys.name(59)) // Shift
    }

    @Test
    fun plainCharactersAreLeftToTheInputConnection() {
        assertNull(Keys.forDocument(29, ctrl = false, shift = false, alt = false))
        assertNull(Keys.forDocument(62, ctrl = false, shift = false, alt = false))
        assertEquals(KeyEvent("a", true, false, false), Keys.forDocument(29, true, false, false))
        assertEquals(KeyEvent("Left", false, true, false), Keys.forDocument(21, false, true, false))
    }

    @Test
    fun shortcutsShowAsTyped() {
        assertEquals("Ctrl++", Keys.display("Ctrl+plus"))
        assertEquals("Ctrl+-", Keys.display("Ctrl+minus"))
        val shown = menubar().flatMap { it.entries }.mapNotNull { it.item?.shortcut }.map(Keys::display)
        assert(shown.contains("Ctrl+O"))
        assert(shown.none { "plus" in it || "minus" in it })
    }

    @Test
    fun ctrlOAsksTheAppToOpen() {
        Document.newText().use { d ->
            assertEquals(Outcome.Invoke("app.open"), d.key(Keys.forDocument(43, true, false, false)!!))
        }
    }
}
