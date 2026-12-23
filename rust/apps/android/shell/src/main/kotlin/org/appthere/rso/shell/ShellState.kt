package org.appthere.rso.shell

import org.appthere.rso.ffi.BoxValues
import org.appthere.rso.ffi.CommandState
import org.appthere.rso.ffi.StateUpdate
import org.appthere.rso.ffi.Status

/**
 * What the screen shows of the document: every command's state, the style and font boxes and
 * the status. The document sends only what changed, so this keeps the rest. Immutable, so a
 * Compose state holding it recomposes on each update.
 */
data class ShellState(
    val commands: Map<String, CommandState> = emptyMap(),
    val boxes: BoxValues? = null,
    val status: Status = Status("", "", false, 1u, 1u, 0uL, 0uL, 100u),
    val generation: ULong = 0uL,
) {
    fun apply(update: StateUpdate): ShellState = copy(
        commands = commands + update.commands.associateBy { it.command },
        boxes = update.boxes ?: boxes,
        status = update.status,
        generation = update.generation,
    )

    /** Commands the document doesn't track, the window's own, are always enabled. */
    fun isEnabled(id: String): Boolean = commands[id]?.enabled ?: true

    fun isChecked(id: String): Boolean = commands[id]?.checked ?: false
}
