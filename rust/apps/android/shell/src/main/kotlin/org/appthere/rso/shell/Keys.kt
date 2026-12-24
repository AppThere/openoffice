package org.appthere.rso.shell

import org.appthere.rso.ffi.KeyEvent

/**
 * Android key codes in the document's terms, as the GTK and Windows shells map theirs. The
 * numbers are `android.view.KeyEvent.KEYCODE_*`, so this needs no Android classes; they matter
 * for hardware keyboards, since the on-screen keyboard types through the input connection.
 */
object Keys {
    fun name(code: Int): String? = when (code) {
        21 -> "Left"
        22 -> "Right"
        19 -> "Up"
        20 -> "Down"
        122 -> "Home"
        123 -> "End"
        92 -> "PageUp"
        93 -> "PageDown"
        66, 160 -> "Enter"
        67 -> "Backspace"
        112 -> "Delete"
        124 -> "Insert"
        111 -> "Escape"
        61 -> "Tab"
        62 -> "Space"
        // "=" and the plus keys are all "+", so Ctrl+= zooms as Ctrl++ does.
        70, 81, 157 -> "+"
        69, 156 -> "-"
        55 -> ","
        56 -> "."
        76 -> "/"
        74 -> ";"
        75 -> "'"
        68 -> "`"
        71 -> "["
        73 -> "\\"
        72 -> "]"
        in 29..54 -> ('a' + (code - 29)).toString()
        in 7..16 -> ('0' + (code - 7)).toString()
        in 144..153 -> ('0' + (code - 144)).toString()
        in 131..142 -> "F${code - 130}"
        else -> null
    }

    /**
     * The key event to send the document, or null when the key is left to text input: a
     * character typed with no Ctrl or Alt goes through the input connection, so the keyboard's
     * composition works.
     */
    fun forDocument(code: Int, ctrl: Boolean, shift: Boolean, alt: Boolean): KeyEvent? {
        val name = name(code) ?: return null
        val typed = name.length == 1 || name == "Space"
        if (typed && !ctrl && !alt) return null
        return KeyEvent(name, ctrl, shift, alt)
    }

    /** A shortcut as a menu shows it: `Ctrl+plus` reads `Ctrl++`. */
    fun display(shortcut: String): String {
        if (shortcut.endsWith("++")) return shortcut
        val parts = shortcut.split('+').toMutableList()
        parts[parts.lastIndex] = when (val last = parts.last()) {
            "plus" -> "+"
            "minus" -> "-"
            "Return" -> "Enter"
            else -> if (last.length == 1) last.uppercase() else last
        }
        return parts.joinToString("+")
    }
}
