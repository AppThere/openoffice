package org.appthere.rso.shell

import org.appthere.rso.ffi.ChoiceOption
import org.appthere.rso.ffi.FieldKind
import org.appthere.rso.ffi.FieldValue
import org.appthere.rso.ffi.FormField
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class FormValuesTest {
    @Test
    fun colors() {
        assertEquals("#FF8000", FormValues.colorText(FieldValue.Number(0xFF8000.toDouble())))
        assertEquals(FieldValue.Number(0x00FF00.toDouble()), FormValues.parseColor("#00ff00"))
        assertEquals(FieldValue.Empty, FormValues.parseColor(" "))
        assertNull(FormValues.parseColor("green"))
    }

    @Test
    fun choicesAndNumbers() {
        val o = listOf(ChoiceOption(0, "Left"), ChoiceOption(3, "Centre"))
        assertEquals(1, FormValues.choiceIndex(o, FieldValue.Number(3.0)))
        assertEquals(FieldValue.Number(3.0), FormValues.choice(o, 1))
        assertEquals(FieldValue.Number(3.0), FormValues.parseNumber("2,6", integer = true))
        assertNull(FormValues.parseNumber("x", integer = false))
        assertEquals("Indent (cm)", FormValues.label(FormField("i", "Indent", FieldKind.Length(0.0, 10.0), false)))
    }
}
