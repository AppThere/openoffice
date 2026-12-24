package org.appthere.rso.writer

import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.FormatAlignLeft
import androidx.compose.material.icons.automirrored.filled.FormatAlignRight
import androidx.compose.material.icons.automirrored.filled.FormatListBulleted
import androidx.compose.material.icons.automirrored.filled.Redo
import androidx.compose.material.icons.automirrored.filled.Undo
import androidx.compose.material.icons.filled.ContentCopy
import androidx.compose.material.icons.filled.ContentCut
import androidx.compose.material.icons.filled.ContentPaste
import androidx.compose.material.icons.filled.FindReplace
import androidx.compose.material.icons.filled.FolderOpen
import androidx.compose.material.icons.filled.FormatAlignCenter
import androidx.compose.material.icons.filled.FormatBold
import androidx.compose.material.icons.filled.FormatItalic
import androidx.compose.material.icons.filled.FormatListNumbered
import androidx.compose.material.icons.filled.FormatUnderlined
import androidx.compose.material.icons.filled.Link
import androidx.compose.material.icons.filled.NoteAdd
import androidx.compose.material.icons.filled.PictureAsPdf
import androidx.compose.material.icons.filled.Save
import androidx.compose.material.icons.filled.SaveAs
import androidx.compose.material.icons.filled.ZoomIn
import androidx.compose.material.icons.filled.ZoomOut
import androidx.compose.ui.graphics.vector.ImageVector
import org.appthere.rso.ffi.UiItem

/** Material symbols for the UI model's neutral icon keys; a key with none shows its label. */
object ToolIcons {
    fun of(item: UiItem): ImageVector? = when (item.command) {
        "writer.list.numbering" -> Icons.Filled.FormatListNumbered
        else -> of(item.icon)
    }

    fun of(key: String?): ImageVector? = when (key) {
        "document-new" -> Icons.Filled.NoteAdd
        "document-open" -> Icons.Filled.FolderOpen
        "document-save" -> Icons.Filled.Save
        "document-save-as" -> Icons.Filled.SaveAs
        "export-pdf" -> Icons.Filled.PictureAsPdf
        "edit-cut" -> Icons.Filled.ContentCut
        "edit-copy" -> Icons.Filled.ContentCopy
        "edit-paste" -> Icons.Filled.ContentPaste
        "edit-undo" -> Icons.AutoMirrored.Filled.Undo
        "edit-redo" -> Icons.AutoMirrored.Filled.Redo
        "edit-find-replace" -> Icons.Filled.FindReplace
        "insert-link" -> Icons.Filled.Link
        "format-text-bold" -> Icons.Filled.FormatBold
        "format-text-italic" -> Icons.Filled.FormatItalic
        "format-text-underline" -> Icons.Filled.FormatUnderlined
        "format-justify-left" -> Icons.AutoMirrored.Filled.FormatAlignLeft
        "format-justify-center" -> Icons.Filled.FormatAlignCenter
        "format-justify-right" -> Icons.AutoMirrored.Filled.FormatAlignRight
        "list-bullets" -> Icons.AutoMirrored.Filled.FormatListBulleted
        "zoom-in" -> Icons.Filled.ZoomIn
        "zoom-out" -> Icons.Filled.ZoomOut
        else -> null
    }
}
