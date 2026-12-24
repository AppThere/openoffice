package org.appthere.rso.shell

import org.appthere.rso.ffi.ChoiceOption
import org.appthere.rso.ffi.FieldKind
import org.appthere.rso.ffi.FieldValue
import org.appthere.rso.ffi.FormField
import kotlin.math.roundToLong

/** Form values as a native form shows them: a colour as `#RRGGBB`, a choice by its index. */
object FormValues {
    fun colorText(v: FieldValue): String = when (v) {
        is FieldValue.Number -> "#%06X".format(v.value.toLong() and 0xFFFFFF)
        is FieldValue.Text -> v.value
        else -> ""
    }

    /** A colour typed as `#RRGGBB` or `RRGGBB`; Empty when blank, null when it isn't one. */
    fun parseColor(text: String): FieldValue? {
        val t = text.trim().trimStart('#')
        if (t.isEmpty()) return FieldValue.Empty
        val rgb = if (t.length == 6) t.toIntOrNull(16) else null
        return rgb?.let { FieldValue.Number(it.toDouble()) }
    }

    fun choiceIndex(options: List<ChoiceOption>, v: FieldValue): Int =
        if (v is FieldValue.Number) options.indexOfFirst { it.value == v.value.roundToLong() } else -1

    fun choice(options: List<ChoiceOption>, index: Int): FieldValue =
        options.getOrNull(index)?.let { FieldValue.Number(it.value.toDouble()) } ?: FieldValue.Empty

    /** A number as typed, or Empty when blank; null when it isn't a number. */
    fun parseNumber(text: String, integer: Boolean): FieldValue? {
        val t = text.trim()
        if (t.isEmpty()) return FieldValue.Empty
        val n = t.replace(',', '.').toDoubleOrNull() ?: return null
        return FieldValue.Number(if (integer) n.roundToLong().toDouble() else n)
    }

    fun numberText(v: FieldValue, integer: Boolean): String = when (v) {
        is FieldValue.Number -> if (integer) v.value.roundToLong().toString() else v.value.toString()
        else -> ""
    }

    fun text(v: FieldValue): String = when (v) {
        is FieldValue.Text -> v.value
        is FieldValue.Number -> v.value.toString()
        else -> ""
    }

    fun fromText(text: String): FieldValue = if (text.isEmpty()) FieldValue.Empty else FieldValue.Text(text)

    fun label(f: FormField): String = when (f.kind) {
        is FieldKind.Length -> "${f.label} (cm)"
        is FieldKind.Points -> "${f.label} (pt)"
        else -> f.label
    }
}
