package org.appthere.rso.writer

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertTextEquals
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.lifecycle.ViewModelProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/** Drives the real screen on an emulator, as the Windows app's self-test drives its window. */
@RunWith(AndroidJUnit4::class)
class WriterScreenTest {
    @get:Rule
    val rule = createAndroidComposeRule<MainActivity>()

    private val model get() = ViewModelProvider(rule.activity)[WriterModel::class.java]

    @Test
    fun opensReadingWithTheStatusLine() {
        rule.onNodeWithTag("document").assertIsDisplayed()
        rule.onNodeWithTag("status-page").assertTextEquals("Page 1 of 1")
        rule.onNodeWithTag("formatting-bar").assertDoesNotExist()
    }

    @Test
    fun editingShowsTheFormattingBarAndTypingCounts() {
        rule.onNodeWithTag("edit").performClick()
        rule.onNodeWithTag("formatting-bar").assertIsDisplayed()
        rule.runOnUiThread { model.session.commit("Hello world") }
        rule.waitForIdle()
        assertEquals(2uL, model.state.status.words)
        assertTrue(model.state.status.modified)

        rule.onNodeWithTag("tool-writer.format.bold").performClick()
        rule.waitForIdle()
        assertTrue(model.state.isChecked("writer.format.bold"))

        rule.onNodeWithTag("edit").performClick()
        rule.onNodeWithTag("formatting-bar").assertDoesNotExist()
        rule.onNodeWithTag("status-words").assertTextEquals("2 words, 11 characters")
    }

    @Test
    fun insertTableFromTheMenuAsksForItsSize() {
        rule.onNodeWithTag("menus").performClick()
        rule.onNodeWithText("Insert").performClick()
        rule.onNodeWithTag("menu-writer.insert.table").performClick()
        rule.onNodeWithTag("form-ok").assertIsDisplayed().performClick()
        rule.waitForIdle()
        assertFalse(model.pending is Pending.Form)
        assertTrue(model.session.document.accessibleText().paragraphs.size > 1)
    }
}
