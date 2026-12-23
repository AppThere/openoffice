package org.appthere.rso.writer

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.RectF
import android.text.InputType
import android.view.GestureDetector
import android.view.KeyEvent as AndroidKeyEvent
import android.view.MotionEvent
import android.view.ScaleGestureDetector
import android.view.View
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeInfo
import android.view.inputmethod.BaseInputConnection
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputConnection
import android.view.inputmethod.InputMethodManager
import android.widget.OverScroller
import org.appthere.rso.ffi.CanvasRect
import org.appthere.rso.ffi.Document
import org.appthere.rso.ffi.Outcome
import org.appthere.rso.ffi.PixelFormat
import org.appthere.rso.shell.Keys
import org.appthere.rso.shell.WriterSession
import java.nio.ByteBuffer
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

/**
 * The pages, drawn from the document's CPU rendering, with the caret, selection and touch
 * handles over them. Positions are in the document's units, which are dp here; the pages are
 * rendered at the screen's density.
 *
 * Reading comes first: taps only place the caret while editing, so scrolling and zooming a
 * document can't change it.
 */
@SuppressLint("ViewConstructor")
class DocumentView(context: Context, private val onCommand: (String) -> Unit) : View(context) {
    var session: WriterSession? = null
        set(value) {
            field = value
            pages.clear()
            scrollPos = 0f to 0f
            layoutDocument()
        }

    /** The document, while its session is open: the keyboard can call in after it's closed. */
    private val document: Document? get() = session?.takeUnless { it.isClosed }?.document

    var editing = false
        set(value) {
            if (field == value) return
            field = value
            isFocusableInTouchMode = value
            val imm = context.getSystemService(InputMethodManager::class.java)
            if (value) {
                requestFocus()
                imm.restartInput(this)
                imm.showSoftInput(this, 0)
            } else {
                imm.hideSoftInputFromWindow(windowToken, 0)
            }
            invalidate()
        }

    private val density get() = resources.displayMetrics.density
    private var scrollPos = 0f to 0f
    private val scroller = OverScroller(context)
    private val pages = HashMap<Int, Pair<ULong, Bitmap>>()
    private val pagePaint = Paint(Paint.FILTER_BITMAP_FLAG)
    private val shadow = Paint().apply { color = Color.argb(40, 0, 0, 0) }
    private val selectionPaint = Paint().apply { color = Color.argb(80, 51, 102, 204) }
    private val caretPaint = Paint().apply { color = Color.BLACK }
    private val handlePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.rgb(51, 102, 204) }

    init {
        setBackgroundColor(Color.rgb(230, 230, 230))
        isFocusable = true
        contentDescription = "Document"
        importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_YES
    }

    /** The document changed: draw it again, and tell the keyboard where the caret is. */
    fun refresh() {
        layoutDocument()
        val doc = document ?: return
        if (editing) {
            val s = doc.surrounding()
            val p = doc.preedit()
            if (s != null) {
                val start = minOf(s.cursor, s.anchor).toInt()
                val end = maxOf(s.cursor, s.anchor).toInt()
                val composeStart = if (p != null) start - p.text.length else -1
                context.getSystemService(InputMethodManager::class.java)
                    .updateSelection(this, start, end, composeStart, if (p != null) start else -1)
            }
        }
        sendAccessibilityEvent(AccessibilityEvent.TYPE_WINDOW_CONTENT_CHANGED)
    }

    private fun layoutDocument() {
        val doc = document ?: return
        if (width > 0) doc.setViewport(width / density.toDouble(), height / density.toDouble())
        clampScroll()
        invalidate()
    }

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        layoutDocument()
        if (editing) scrollToCaret()
    }

    // ----- drawing -----

    private fun toScreen(r: CanvasRect) = RectF(
        ((r.x - scrollPos.first) * density).toFloat(),
        ((r.y - scrollPos.second) * density).toFloat(),
        ((r.x + r.width - scrollPos.first) * density).toFloat(),
        ((r.y + r.height - scrollPos.second) * density).toFloat(),
    )

    private fun toDocument(x: Float, y: Float) = (x / density + scrollPos.first).toDouble() to (y / density + scrollPos.second).toDouble()

    override fun onDraw(canvas: Canvas) {
        val doc = document ?: return
        val generation = doc.generation()
        val visible = RectF(0f, 0f, width.toFloat(), height.toFloat())
        doc.pageRects().forEachIndexed { i, rect ->
            val r = toScreen(rect)
            if (!RectF.intersects(r, visible)) return@forEachIndexed
            canvas.drawRect(r.left + 2, r.top + 2, r.right + 2, r.bottom + 2, shadow)
            bitmap(doc, i, generation)?.let { canvas.drawBitmap(it, null, r, pagePaint) }
        }
        val selection = doc.selectionRects()
        selection.forEach { canvas.drawRect(toScreen(it), selectionPaint) }
        if (editing) {
            if (selection.isEmpty()) {
                doc.caretRect()?.let { c ->
                    val r = toScreen(c)
                    canvas.drawRect(r.left, r.top, r.left + max(2f, density), r.bottom, caretPaint)
                }
            } else {
                handles(selection)?.let { (a, b) ->
                    canvas.drawCircle(a.first, a.second + handleRadius, handleRadius, handlePaint)
                    canvas.drawCircle(b.first, b.second + handleRadius, handleRadius, handlePaint)
                }
            }
        }
    }

    private fun bitmap(doc: Document, page: Int, generation: ULong): Bitmap? {
        pages[page]?.let { (g, b) -> if (g == generation) return b }
        val image = doc.renderPage(page.toUInt(), density.toDouble(), PixelFormat.RGBA) ?: return null
        val bitmap = Bitmap.createBitmap(image.width.toInt(), image.height.toInt(), Bitmap.Config.ARGB_8888)
        if (image.stride.toInt() == image.width.toInt() * 4) {
            bitmap.copyPixelsFromBuffer(ByteBuffer.wrap(image.data))
        } else {
            val packed = ByteArray(image.width.toInt() * 4 * image.height.toInt())
            for (row in 0 until image.height.toInt()) {
                System.arraycopy(image.data, row * image.stride.toInt(), packed, row * image.width.toInt() * 4, image.width.toInt() * 4)
            }
            bitmap.copyPixelsFromBuffer(ByteBuffer.wrap(packed))
        }
        pages.put(page, generation to bitmap)?.second?.recycle()
        return bitmap
    }

    private val handleRadius get() = 10 * density

    /** The selection's start and end on screen: the bottom-left of the first rectangle, the bottom-right of the last. */
    private fun handles(selection: List<CanvasRect>): Pair<Pair<Float, Float>, Pair<Float, Float>>? {
        if (selection.isEmpty()) return null
        val first = toScreen(selection.first())
        val last = toScreen(selection.last())
        return (first.left to first.bottom) to (last.right to last.bottom)
    }

    // ----- scrolling and zoom -----

    private fun clampScroll() {
        val doc = document ?: return
        val size = doc.contentSize()
        val maxX = max(0.0, size.width - width / density).toFloat()
        val maxY = max(0.0, size.height - height / density).toFloat()
        scrollPos = scrollPos.first.coerceIn(0f, maxX) to scrollPos.second.coerceIn(0f, maxY)
    }

    private fun scrollBy(dx: Float, dy: Float) {
        scrollPos = scrollPos.first + dx / density to scrollPos.second + dy / density
        clampScroll()
        invalidate()
    }

    fun scrollToCaret() {
        val c = document?.caretRect() ?: return
        val top = scrollPos.second
        val bottom = top + height / density
        val margin = 24f
        val y = when {
            c.y < top -> c.y.toFloat() - margin
            c.y + c.height > bottom -> (c.y + c.height).toFloat() - height / density + margin
            else -> return
        }
        scrollPos = scrollPos.first to y
        clampScroll()
        invalidate()
    }

    override fun computeScroll() {
        if (scroller.computeScrollOffset()) {
            scrollPos = scroller.currX / density to scroller.currY / density
            clampScroll()
            postInvalidateOnAnimation()
        }
    }

    // ----- touch -----

    private enum class Drag { NONE, SELECT, START_HANDLE, END_HANDLE }
    private var drag = Drag.NONE

    private val gestures = GestureDetector(context, object : GestureDetector.SimpleOnGestureListener() {
        override fun onDown(e: MotionEvent): Boolean {
            scroller.forceFinished(true)
            return true
        }

        override fun onScroll(e1: MotionEvent?, e2: MotionEvent, dx: Float, dy: Float): Boolean {
            if (drag != Drag.NONE) return false
            scrollBy(dx, dy)
            return true
        }

        override fun onFling(e1: MotionEvent?, e2: MotionEvent, vx: Float, vy: Float): Boolean {
            val doc = document ?: return false
            val size = doc.contentSize()
            scroller.fling(
                (scrollPos.first * density).roundToInt(), (scrollPos.second * density).roundToInt(), -vx.roundToInt(), -vy.roundToInt(),
                0, max(0, ((size.width - width / density) * density).roundToInt()),
                0, max(0, ((size.height - height / density) * density).roundToInt()),
            )
            postInvalidateOnAnimation()
            return true
        }

        override fun onSingleTapConfirmed(e: MotionEvent): Boolean {
            if (!editing) return false
            click(e.x, e.y, 1u, extend = false)
            context.getSystemService(InputMethodManager::class.java).run {
                restartInput(this@DocumentView)
                showSoftInput(this@DocumentView, 0)
            }
            return true
        }

        override fun onDoubleTap(e: MotionEvent): Boolean {
            if (!editing) return false
            click(e.x, e.y, 2u, extend = false)
            return true
        }

        override fun onLongPress(e: MotionEvent) {
            if (!editing) return
            performHapticFeedback(android.view.HapticFeedbackConstants.LONG_PRESS)
            click(e.x, e.y, 2u, extend = false)
            drag = Drag.SELECT
        }
    })

    private val pinch = ScaleGestureDetector(context, object : ScaleGestureDetector.SimpleOnScaleGestureListener() {
        override fun onScale(detector: ScaleGestureDetector): Boolean {
            val doc = document ?: return false
            doc.setZoom((doc.zoom() * detector.scaleFactor).coerceIn(0.25, 5.0))
            pages.clear()
            layoutDocument()
            return true
        }
    })

    private fun click(x: Float, y: Float, clicks: UInt, extend: Boolean) {
        val (dx, dy) = toDocument(x, y)
        handle(document?.click(dx, dy, clicks, extend))
    }

    private fun handle(outcome: Outcome?) {
        if (outcome is Outcome.Invoke) onCommand(outcome.command)
        invalidate()
    }

    /** Which handle a touch at (x, y) grabs, if any. */
    private fun hitHandle(x: Float, y: Float): Drag {
        val sel = document?.selectionRects() ?: return Drag.NONE
        val (a, b) = handles(sel) ?: return Drag.NONE
        val reach = handleRadius * 2.5f
        fun near(p: Pair<Float, Float>) = Math.hypot((x - p.first).toDouble(), (y - p.second - handleRadius).toDouble()) < reach
        return when {
            near(b) -> Drag.END_HANDLE
            near(a) -> Drag.START_HANDLE
            else -> Drag.NONE
        }
    }

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(e: MotionEvent): Boolean {
        if (editing && e.actionMasked == MotionEvent.ACTION_DOWN) {
            drag = hitHandle(e.x, e.y)
            if (drag == Drag.START_HANDLE) {
                // Anchor the selection at its end, so moving the start extends from there.
                val sel = document!!.selectionRects()
                val last = toScreen(sel.last())
                click(last.right - 1, last.centerY(), 1u, extend = false)
            }
            if (drag != Drag.NONE) return true
        }
        if (drag != Drag.NONE && e.actionMasked == MotionEvent.ACTION_MOVE) {
            // Above the finger, so the text being selected isn't under it.
            val y = if (drag == Drag.SELECT) e.y else e.y - handleRadius * 2
            when (drag) {
                Drag.SELECT -> handle(document?.drag(toDocument(e.x, y).first, toDocument(e.x, y).second))
                else -> click(e.x, y, 1u, extend = true)
            }
            return true
        }
        if (e.actionMasked == MotionEvent.ACTION_UP || e.actionMasked == MotionEvent.ACTION_CANCEL) {
            val was = drag
            drag = Drag.NONE
            if (was != Drag.NONE) return true
        }
        pinch.onTouchEvent(e)
        if (pinch.isInProgress) return true
        return gestures.onTouchEvent(e) || super.onTouchEvent(e)
    }

    // ----- keyboards -----

    override fun onCheckIsTextEditor() = editing

    override fun onCreateInputConnection(info: EditorInfo): InputConnection? {
        if (!editing) return null
        info.inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE or
            InputType.TYPE_TEXT_FLAG_CAP_SENTENCES or InputType.TYPE_TEXT_FLAG_AUTO_CORRECT
        info.imeOptions = EditorInfo.IME_FLAG_NO_FULLSCREEN or EditorInfo.IME_ACTION_NONE or EditorInfo.IME_FLAG_NO_ENTER_ACTION
        document?.surrounding()?.let {
            info.initialSelStart = minOf(it.cursor, it.anchor).toInt()
            info.initialSelEnd = maxOf(it.cursor, it.anchor).toInt()
        }
        return DocumentInput()
    }

    /**
     * The on-screen keyboard's view of the document: the caret's paragraph, so word suggestions
     * and autocorrect see the words around the caret.
     */
    private inner class DocumentInput : BaseInputConnection(this@DocumentView, false) {
        private val doc get() = document

        override fun commitText(text: CharSequence, newCursorPosition: Int): Boolean {
            val d = doc ?: return false
            d.setPreedit("", 0u)
            handle(d.commit(text.toString()))
            scrollToCaret()
            return true
        }

        override fun setComposingText(text: CharSequence, newCursorPosition: Int): Boolean {
            doc?.setPreedit(text.toString(), text.length.toUInt())
            invalidate()
            return true
        }

        override fun finishComposingText(): Boolean {
            val d = doc ?: return false
            val p = d.preedit() ?: return true
            d.setPreedit("", 0u)
            if (p.text.isNotEmpty()) handle(d.commit(p.text))
            return true
        }

        override fun deleteSurroundingText(beforeLength: Int, afterLength: Int): Boolean {
            val d = doc ?: return false
            if (afterLength > 0) d.deleteSurrounding(0, afterLength.toUInt())
            if (beforeLength > 0) handle(d.deleteSurrounding(-beforeLength, beforeLength.toUInt()))
            invalidate()
            return true
        }

        override fun setSelection(start: Int, end: Int): Boolean {
            val d = doc ?: return false
            if (start < 0 || end < 0) return false
            val done = d.selectSurrounding(start.toUInt(), end.toUInt())
            invalidate()
            return done
        }

        override fun getTextBeforeCursor(n: Int, flags: Int): CharSequence {
            val s = doc?.surrounding() ?: return ""
            val at = minOf(s.cursor, s.anchor).toInt().coerceIn(0, s.text.length)
            return s.text.substring(max(0, at - n), at)
        }

        override fun getTextAfterCursor(n: Int, flags: Int): CharSequence {
            val s = doc?.surrounding() ?: return ""
            val at = maxOf(s.cursor, s.anchor).toInt().coerceIn(0, s.text.length)
            return s.text.substring(at, min(s.text.length, at + n))
        }

        override fun getSelectedText(flags: Int): CharSequence? {
            val s = doc?.surrounding() ?: return null
            if (s.cursor == s.anchor) return null
            return s.text.substring(minOf(s.cursor, s.anchor).toInt(), maxOf(s.cursor, s.anchor).toInt().coerceAtMost(s.text.length))
        }

        override fun sendKeyEvent(event: AndroidKeyEvent): Boolean {
            if (event.action == AndroidKeyEvent.ACTION_DOWN) onKeyDown(event.keyCode, event)
            return true
        }

        override fun performContextMenuAction(id: Int): Boolean {
            val command = when (id) {
                android.R.id.selectAll -> "writer.edit.select_all"
                android.R.id.cut -> "writer.edit.cut"
                android.R.id.copy -> "writer.edit.copy"
                android.R.id.paste -> "writer.edit.paste"
                else -> return false
            }
            onCommand(command)
            return true
        }
    }

    override fun onKeyDown(keyCode: Int, event: AndroidKeyEvent): Boolean {
        val doc = document ?: return super.onKeyDown(keyCode, event)
        val key = Keys.forDocument(keyCode, event.isCtrlPressed, event.isShiftPressed, event.isAltPressed)
        if (key != null) {
            if (!editing && key.name !in setOf("Up", "Down", "PageUp", "PageDown") && !key.ctrl) return super.onKeyDown(keyCode, event)
            handle(doc.key(key))
            scrollToCaret()
            return true
        }
        val c = event.unicodeChar
        if (editing && c != 0 && !event.isCtrlPressed) {
            handle(doc.commit(String(Character.toChars(c))))
            scrollToCaret()
            return true
        }
        return super.onKeyDown(keyCode, event)
    }

    // ----- accessibility -----

    override fun onInitializeAccessibilityNodeInfo(info: AccessibilityNodeInfo) {
        super.onInitializeAccessibilityNodeInfo(info)
        val text = document?.accessibleText() ?: return
        info.className = if (editing) "android.widget.EditText" else "android.widget.TextView"
        info.text = text.text
        info.isEditable = editing
        info.isMultiLine = true
        info.setTextSelection(minOf(text.caret, text.anchor).toInt(), maxOf(text.caret, text.anchor).toInt())
    }
}
