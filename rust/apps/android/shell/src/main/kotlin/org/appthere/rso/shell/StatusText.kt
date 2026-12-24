package org.appthere.rso.shell

import org.appthere.rso.ffi.Status

/** The title and status texts, as the GTK and Windows windows write them. */
object StatusText {
    fun title(s: Status): String = (if (s.modified) "• " else "") + s.title

    fun page(s: Status): String = "Page ${s.page} of ${s.pages}"

    fun words(s: Status): String =
        "${s.words} ${if (s.words == 1UL) "word" else "words"}, " +
            "${s.characters} ${if (s.characters == 1UL) "character" else "characters"}"

    fun zoom(s: Status): String = "${s.zoomPercent}%"
}
