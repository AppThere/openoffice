package org.appthere.rso.writer

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Checkbox
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExposedDropdownMenuBox
import androidx.compose.material3.ExposedDropdownMenuDefaults
import androidx.compose.material3.MenuAnchorType
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import org.appthere.rso.ffi.FieldKind
import org.appthere.rso.ffi.FieldValue
import org.appthere.rso.ffi.FormField
import org.appthere.rso.ffi.FormSpec
import org.appthere.rso.shell.FormValues

/**
 * A form the document asks for (Insert Table, Paragraph), built from its fields. What's typed
 * is kept as text until OK, so a half-typed number isn't lost; OK refuses what doesn't parse.
 */
@Composable
fun FormDialog(form: FormSpec, values: List<FieldValue>, onDone: (List<FieldValue>?) -> Unit) {
    val texts = remember(form.id) {
        mutableStateListOf(*form.fields.zip(values) { f, v -> initialText(f, v) }.toTypedArray())
    }
    var problem by remember(form.id) { mutableStateOf<String?>(null) }
    AlertDialog(
        onDismissRequest = { onDone(null) },
        title = { Text(form.plainTitle) },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                form.fields.forEachIndexed { i, f -> Field(f, texts[i]) { texts[i] = it } }
                problem?.let { Text(it) }
            }
        },
        confirmButton = {
            TextButton(modifier = Modifier.testTag("form-ok"), onClick = {
                val parsed = form.fields.mapIndexed { i, f -> parse(f, texts[i]) }
                val bad = parsed.indexOfFirst { it == null }
                if (bad >= 0) problem = "“${texts[bad]}” isn't a valid ${FormValues.label(form.fields[bad]).lowercase()}"
                else onDone(parsed.map { it!! })
            }) { Text("OK") }
        },
        dismissButton = { TextButton(onClick = { onDone(null) }) { Text("Cancel") } },
    )
}

private fun initialText(f: FormField, v: FieldValue): String = when (val k = f.kind) {
    is FieldKind.Bool -> if (v is FieldValue.Bool && v.value) "true" else "false"
    is FieldKind.Color -> FormValues.colorText(v)
    is FieldKind.Choice -> FormValues.choiceIndex(k.options, v).toString()
    is FieldKind.Integer -> FormValues.numberText(v, integer = true)
    is FieldKind.Length, is FieldKind.Points -> FormValues.numberText(v, integer = false)
    is FieldKind.Text -> FormValues.text(v)
}

private fun parse(f: FormField, text: String): FieldValue? = when (val k = f.kind) {
    is FieldKind.Bool -> FieldValue.Bool(text == "true")
    is FieldKind.Color -> FormValues.parseColor(text)
    is FieldKind.Choice -> FormValues.choice(k.options, text.toIntOrNull() ?: -1)
    is FieldKind.Integer -> FormValues.parseNumber(text, integer = true)
    is FieldKind.Length, is FieldKind.Points -> FormValues.parseNumber(text, integer = false)
    is FieldKind.Text -> FormValues.fromText(text)
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun Field(f: FormField, text: String, onChange: (String) -> Unit) {
    val label = FormValues.label(f)
    when (val k = f.kind) {
        is FieldKind.Bool -> Row(verticalAlignment = Alignment.CenterVertically) {
            Checkbox(checked = text == "true", onCheckedChange = { onChange(it.toString()) })
            Text(label)
        }
        is FieldKind.Choice -> {
            var open by remember { mutableStateOf(false) }
            ExposedDropdownMenuBox(expanded = open, onExpandedChange = { open = it }) {
                OutlinedTextField(
                    value = k.options.getOrNull(text.toIntOrNull() ?: -1)?.label ?: "",
                    onValueChange = {},
                    readOnly = true,
                    label = { Text(label) },
                    trailingIcon = { ExposedDropdownMenuDefaults.TrailingIcon(expanded = open) },
                    modifier = Modifier.menuAnchor(MenuAnchorType.PrimaryNotEditable).fillMaxWidth(),
                )
                ExposedDropdownMenu(expanded = open, onDismissRequest = { open = false }) {
                    k.options.forEachIndexed { i, o ->
                        DropdownMenuItem(text = { Text(o.label) }, onClick = { onChange(i.toString()); open = false })
                    }
                }
            }
        }
        else -> OutlinedTextField(
            value = text,
            onValueChange = onChange,
            label = { Text(label) },
            singleLine = true,
            keyboardOptions = when (k) {
                is FieldKind.Integer -> KeyboardOptions(keyboardType = KeyboardType.Number)
                is FieldKind.Length, is FieldKind.Points -> KeyboardOptions(keyboardType = KeyboardType.Decimal)
                else -> KeyboardOptions.Default
            },
            modifier = Modifier.fillMaxWidth().testTag("field-${f.name}"),
        )
    }
}
