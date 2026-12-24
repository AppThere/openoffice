package org.appthere.rso.shell

import org.appthere.rso.ffi.UiMenu
import org.appthere.rso.ffi.UiMenuEntry
import org.appthere.rso.ffi.UiMenuEntryKind

/** A menu entry with what its submenu holds. */
data class MenuNode(val entry: UiMenuEntry, val children: List<MenuNode>)

/** The menus come over the FFI flat, each entry with its depth; Compose wants them nested. */
object MenuTree {
    fun build(menu: UiMenu): List<MenuNode> {
        val root = mutableListOf<MenuNode>()
        val open = mutableListOf(root)
        for (e in menu.entries) {
            val depth = e.depth.toInt()
            while (open.size > depth + 1) open.removeAt(open.lastIndex)
            val children = mutableListOf<MenuNode>()
            open.last().add(MenuNode(e, children))
            if (e.kind == UiMenuEntryKind.SUBMENU) open.add(children)
        }
        return root
    }

    fun count(nodes: List<MenuNode>): Int = nodes.sumOf { 1 + count(it.children) }
}
