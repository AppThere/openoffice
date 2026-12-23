package org.appthere.rso.shell

import org.appthere.rso.ffi.Status
import org.appthere.rso.ffi.UiMenuEntryKind
import org.appthere.rso.ffi.UiTool
import org.appthere.rso.ffi.menubar
import org.appthere.rso.ffi.mobileToolbar
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class MenuAndStatusTest {
    @Test
    fun flatEntriesNestBackIntoSubmenus() {
        val menus = menubar()
        for (m in menus) assertEquals(m.entries.size, MenuTree.count(MenuTree.build(m)))
        val sub = menus.flatMap { MenuTree.build(it) }.first { it.entry.kind == UiMenuEntryKind.SUBMENU }
        assertTrue(sub.children.isNotEmpty())
        assertTrue(sub.children.all { it.entry.depth == sub.entry.depth + 1u })
        assertEquals("File", menus.first().plainLabel)
    }

    @Test
    fun theMobileBarStartsWithUndoAndHasBold() {
        val items = mobileToolbar().tools.filterIsInstance<UiTool.Button>().map { it.item.command }
        assertEquals("writer.edit.undo", items.first())
        assertTrue("writer.format.bold" in items)
    }

    @Test
    fun statusTexts() {
        val s = Status("Letter.odt", "/k", true, 2u, 5u, 120uL, 640uL, 150u)
        assertEquals("• Letter.odt", StatusText.title(s))
        assertEquals("Page 2 of 5", StatusText.page(s))
        assertEquals("120 words, 640 characters", StatusText.words(s))
        assertEquals("1 word, 1 character", StatusText.words(s.copy(words = 1uL, characters = 1uL)))
        assertEquals("150%", StatusText.zoom(s))
    }
}
