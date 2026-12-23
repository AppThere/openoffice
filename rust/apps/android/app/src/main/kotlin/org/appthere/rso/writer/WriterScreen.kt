package org.appthere.rso.writer

import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Done
import androidx.compose.material.icons.filled.Edit
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material.icons.filled.TextFields
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconToggleButton
import androidx.compose.material3.ListItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.VerticalDivider
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import org.appthere.rso.ffi.BoxKind
import org.appthere.rso.ffi.UiItem
import org.appthere.rso.ffi.UiMenu
import org.appthere.rso.ffi.UiMenuEntryKind
import org.appthere.rso.ffi.UiTool
import org.appthere.rso.ffi.menubar
import org.appthere.rso.ffi.mobileToolbar
import org.appthere.rso.shell.MenuNode
import org.appthere.rso.shell.MenuTree
import org.appthere.rso.shell.SaveChoice
import org.appthere.rso.shell.ShellState
import org.appthere.rso.shell.StatusText

/**
 * The phone and tablet window: the document first, with its title and a menu above it. The
 * pencil switches to editing, which brings up the keyboard with the formatting bar above it.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun WriterScreen(model: WriterModel) {
    val state = model.state
    val menus = remember { menubar() }
    val mobile = remember { mobileToolbar() }
    val snackbar = remember { SnackbarHostState() }
    var menu by remember { mutableStateOf<UiMenu?>(null) }
    var formatting by rememberSaveable { mutableStateOf(false) }

    LaunchedEffect(model) { for (m in model.messages) snackbar.showSnackbar(m) }

    Scaffold(
        topBar = {
            if (!model.fullScreen) {
                TopAppBar(
                    title = { Text(StatusText.title(state.status), maxLines = 1, overflow = TextOverflow.Ellipsis) },
                    actions = {
                        if (model.editing) {
                            IconButton(onClick = { formatting = true }, modifier = Modifier.testTag("formatting")) {
                                Icon(Icons.Filled.TextFields, contentDescription = "Text style")
                            }
                        }
                        IconButton(onClick = { model.editing = !model.editing }, modifier = Modifier.testTag("edit")) {
                            if (model.editing) Icon(Icons.Filled.Done, contentDescription = "Done editing")
                            else Icon(Icons.Filled.Edit, contentDescription = "Edit")
                        }
                        Overflow(menus) { menu = it }
                    },
                )
            }
        },
        snackbarHost = { SnackbarHost(snackbar) },
    ) { padding ->
        Column(Modifier.padding(padding).fillMaxSize().imePadding()) {
            val generation = state.generation
            AndroidView(
                factory = { ctx -> DocumentView(ctx, model::invoke) },
                update = { v ->
                    if (v.document !== model.session.document) v.document = model.session.document
                    v.editing = model.editing
                    v.tag = generation
                    v.refresh()
                },
                modifier = Modifier.weight(1f).fillMaxWidth().testTag("document"),
            )
            if (model.editing) {
                FormattingBar(mobile.tools, state, model::invoke)
            } else if (model.statusBar && !model.fullScreen) {
                StatusLine(state)
            }
        }
    }

    menu?.let { m -> MenuSheet(m, state, onDismiss = { menu = null }) { command -> menu = null; model.invoke(command) } }
    if (formatting) TextStyleSheet(state, model, onDismiss = { formatting = false })
    Dialogs(model)
}

@Composable
private fun Overflow(menus: List<UiMenu>, onPick: (UiMenu) -> Unit) {
    var open by remember { mutableStateOf(false) }
    IconButton(onClick = { open = true }, modifier = Modifier.testTag("menus")) {
        Icon(Icons.Filled.MoreVert, contentDescription = "Menus")
    }
    DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
        menus.forEach { m ->
            DropdownMenuItem(text = { Text(m.plainLabel) }, onClick = { open = false; onPick(m) })
        }
    }
}

/** A menu as a sheet: its items in a list, submenus opened in place. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun MenuSheet(menu: UiMenu, state: ShellState, onDismiss: () -> Unit, onInvoke: (String) -> Unit) {
    val tree = remember(menu) { MenuTree.build(menu) }
    var path by remember(menu) { mutableStateOf(listOf<MenuNode>()) }
    val shown = path.lastOrNull()?.children ?: tree
    ModalBottomSheet(onDismissRequest = onDismiss) {
        Text(
            path.lastOrNull()?.entry?.plainLabel ?: menu.plainLabel,
            style = MaterialTheme.typography.titleMedium,
            modifier = Modifier.padding(horizontal = 24.dp, vertical = 8.dp),
        )
        LazyColumn(Modifier.navigationBarsPadding()) {
            if (path.isNotEmpty()) {
                item { ListItem(headlineContent = { Text("Back") }, modifier = Modifier.menuRow { path = path.dropLast(1) }) }
            }
            items(shown) { node ->
                val e = node.entry
                when (e.kind) {
                    UiMenuEntryKind.SEPARATOR -> HorizontalDivider()
                    UiMenuEntryKind.SUBMENU -> ListItem(
                        headlineContent = { Text(e.plainLabel) },
                        trailingContent = { Text("›") },
                        modifier = Modifier.menuRow { path = path + node },
                    )
                    UiMenuEntryKind.ITEM -> {
                        val item = e.item!!
                        val enabled = state.isEnabled(item.command)
                        ListItem(
                            headlineContent = { Text(e.plainLabel) },
                            leadingContent = {
                                when {
                                    item.toggle && state.isChecked(item.command) -> Icon(Icons.Filled.Check, contentDescription = "On")
                                    else -> ToolIcons.of(item)?.let { Icon(it, contentDescription = null) }
                                }
                            },
                            modifier = Modifier.menuRow(enabled) { onInvoke(item.command) }.testTag("menu-${item.command}"),
                        )
                    }
                }
            }
        }
    }
}

private fun Modifier.menuRow(enabled: Boolean = true, onClick: () -> Unit) =
    clickable(enabled = enabled, onClick = onClick).alpha(if (enabled) 1f else 0.38f)

/** The compact formatting bar, above the keyboard while editing. */
@Composable
private fun FormattingBar(tools: List<UiTool>, state: ShellState, onInvoke: (String) -> Unit) {
    Surface(tonalElevation = 3.dp, modifier = Modifier.fillMaxWidth().testTag("formatting-bar")) {
        Row(
            Modifier.horizontalScroll(rememberScrollState()).padding(horizontal = 4.dp).height(48.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            tools.forEach { tool ->
                when (tool) {
                    is UiTool.Button -> ToolButton(tool.item, state, onInvoke)
                    is UiTool.Separator -> VerticalDivider(Modifier.padding(vertical = 12.dp, horizontal = 4.dp))
                    else -> {}
                }
            }
        }
    }
}

@Composable
private fun ToolButton(item: UiItem, state: ShellState, onInvoke: (String) -> Unit) {
    val enabled = state.isEnabled(item.command)
    val icon = @Composable {
        ToolIcons.of(item)?.let { Icon(it, contentDescription = item.plainLabel) } ?: Text(item.plainLabel)
    }
    val tag = Modifier.testTag("tool-${item.command}")
    if (item.toggle) {
        IconToggleButton(
            checked = state.isChecked(item.command),
            onCheckedChange = { onInvoke(item.command) },
            enabled = enabled,
            modifier = tag,
        ) { icon() }
    } else {
        IconButton(onClick = { onInvoke(item.command) }, enabled = enabled, modifier = tag) { icon() }
    }
}

@Composable
private fun StatusLine(state: ShellState) {
    val s = state.status
    Surface(tonalElevation = 1.dp, modifier = Modifier.fillMaxWidth()) {
        Row(
            Modifier.padding(horizontal = 16.dp, vertical = 6.dp).navigationBarsPadding(),
            horizontalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            Text(StatusText.page(s), style = MaterialTheme.typography.bodySmall, modifier = Modifier.testTag("status-page"))
            Text(StatusText.words(s), style = MaterialTheme.typography.bodySmall, modifier = Modifier.testTag("status-words"))
            Spacer(Modifier.weight(1f))
            Text(StatusText.zoom(s), style = MaterialTheme.typography.bodySmall)
        }
    }
}

/** The style, font and size boxes, which don't fit a phone's bar. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun TextStyleSheet(state: ShellState, model: WriterModel, onDismiss: () -> Unit) {
    val boxes = state.boxes
    ModalBottomSheet(onDismissRequest = onDismiss) {
        Column(
            Modifier.padding(horizontal = 24.dp).padding(bottom = 24.dp).navigationBarsPadding(),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            BoxField("Paragraph style", boxes?.style ?: "", "box-style") { model.session.setBox(BoxKind.STYLE, it) }
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                BoxField("Font", boxes?.font ?: "", "box-font", Modifier.weight(1f)) { model.session.setBox(BoxKind.FONT_NAME, it) }
                BoxField("Size", boxes?.size?.let { s -> if (s % 1.0 == 0.0) s.toLong().toString() else s.toString() } ?: "", "box-size", Modifier.width(96.dp)) {
                    model.session.setBox(BoxKind.FONT_SIZE, it)
                }
            }
        }
    }
}

/** A box that applies what's typed when the keyboard's Done is pressed. */
@Composable
private fun BoxField(label: String, value: String, tag: String, modifier: Modifier = Modifier, onSet: (String) -> Unit) {
    var text by remember(value) { mutableStateOf(value) }
    OutlinedTextField(
        value = text,
        onValueChange = { text = it },
        label = { Text(label) },
        singleLine = true,
        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
        keyboardActions = KeyboardActions(onDone = { onSet(text) }),
        modifier = modifier.fillMaxWidth().testTag(tag).semantics { contentDescription = label },
    )
}

@Composable
private fun Dialogs(model: WriterModel) {
    when (val p = model.pending) {
        is Pending.Form -> FormDialog(p.form, p.values) { model.answer(p, it) }
        is Pending.AskToSave -> AlertDialog(
            onDismissRequest = { model.answer(p, SaveChoice.CANCEL) },
            title = { Text("Save changes to “${p.title}”?") },
            text = { Text("Your changes will be lost if you don't save them.") },
            confirmButton = { TextButton(onClick = { model.answer(p, SaveChoice.SAVE) }) { Text("Save") } },
            dismissButton = {
                Row {
                    TextButton(onClick = { model.answer(p, SaveChoice.CANCEL) }) { Text("Cancel") }
                    TextButton(onClick = { model.answer(p, SaveChoice.DISCARD) }) { Text("Don't save") }
                }
            },
        )
        is Pending.Report -> AlertDialog(
            onDismissRequest = { model.answer(p) },
            title = { Text(p.title) },
            text = { Text(p.text) },
            confirmButton = { TextButton(onClick = { model.answer(p) }) { Text("OK") } },
        )
        Pending.About -> AlertDialog(
            onDismissRequest = { model.dismissAbout() },
            title = { Text("Writer") },
            text = { Text("AppThere Writer ${org.appthere.rso.ffi.version()}") },
            confirmButton = { TextButton(onClick = { model.dismissAbout() }) { Text("OK") } },
        )
        null -> {}
    }
}
