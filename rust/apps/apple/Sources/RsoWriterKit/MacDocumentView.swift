#if os(macOS)
import AppKit
import RsoFfi
import RsoShell
import SwiftUI

/// The pages on the Mac: drawn from the document's CPU rendering, with the caret and selection
/// over them, typing through the input method (so dead keys and Japanese input compose), and
/// the pages exposed to VoiceOver as a text area.
final class MacDocumentView: NSView, NSTextInputClient {
    var session: WriterSession? {
        didSet {
            pages.clear()
            refresh()
        }
    }
    var onCommand: (String) -> Void = { _ in }
    private let pages = PageImages()
    private var document: Document? { session.flatMap { $0.isClosed ? nil : $0.document } }

    override var isFlipped: Bool { true }
    override var acceptsFirstResponder: Bool { true }

    /// The scroll view resized: lay the pages out for the new width.
    func viewportChanged(_ size: CGSize) {
        document?.setViewport(width: size.width, height: size.height)
        refresh()
    }

    /// The document changed: resize to its pages and draw again.
    func refresh() {
        guard let doc = document else { return }
        let size = doc.contentSize()
        let width = max(size.width, enclosingScrollView?.contentSize.width ?? 0)
        setFrameSize(CGSize(width: width, height: size.height))
        needsDisplay = true
        inputContext?.invalidateCharacterCoordinates()
        NSAccessibility.post(element: self, notification: .valueChanged)
    }

    func scrollToCaret() {
        if let c = document?.caretRect() { scrollToVisible(c.cg.insetBy(dx: -20, dy: -20)) }
    }

    // ----- drawing -----

    override func draw(_ dirtyRect: NSRect) {
        NSColor.underPageBackgroundColor.setFill()
        dirtyRect.fill()
        guard let doc = document else { return }
        let scale = Double(window?.backingScaleFactor ?? 2)
        for (i, rect) in doc.pageRects().enumerated() where rect.cg.intersects(dirtyRect) {
            let r = rect.cg
            NSColor.black.withAlphaComponent(0.15).setFill()
            r.offsetBy(dx: 2, dy: 2).fill()
            if let image = pages.image(doc, page: UInt32(i), scale: scale) {
                NSImage(cgImage: image, size: r.size)
                    .draw(in: r, from: .zero, operation: .sourceOver, fraction: 1, respectFlipped: true, hints: nil)
            }
        }
        let selection = doc.selectionRects()
        NSColor.selectedTextBackgroundColor.withAlphaComponent(0.5).setFill()
        selection.forEach { $0.cg.fill(using: .sourceOver) }
        if selection.isEmpty, window?.firstResponder === self, let c = doc.caretRect() {
            NSColor.textColor.setFill()
            CGRect(x: c.x, y: c.y, width: 1.5, height: c.height).fill()
        }
    }

    // ----- mouse -----

    override func mouseDown(with event: NSEvent) {
        window?.makeFirstResponder(self)
        let p = convert(event.locationInWindow, from: nil)
        handle(document?.click(x: p.x, y: p.y, clicks: UInt32(event.clickCount), extend: event.modifierFlags.contains(.shift)))
    }

    override func mouseDragged(with event: NSEvent) {
        let p = convert(event.locationInWindow, from: nil)
        handle(document?.drag(x: p.x, y: p.y))
        autoscroll(with: event)
    }

    private func handle(_ outcome: Outcome?) {
        if case let .invoke(command) = outcome { onCommand(command) }
        needsDisplay = true
    }

    // ----- keyboard -----

    override func keyDown(with event: NSEvent) {
        let flags = event.modifierFlags
        let command = flags.contains(.command) || flags.contains(.control)
        let name = Keys.macName(keyCode: event.keyCode) ?? Keys.characterName(event.charactersIgnoringModifiers ?? "")
        if let key = Keys.forDocument(name: name, command: command, shift: flags.contains(.shift), option: flags.contains(.option)),
           document?.preedit() == nil || command {
            handle(document?.key(key: key))
            scrollToCaret()
            return
        }
        interpretKeyEvents([event])
    }

    // NSTextInputClient: the caret's paragraph is the text the input method sees.

    private func text(_ string: Any) -> String {
        (string as? NSAttributedString)?.string ?? (string as? String) ?? ""
    }

    func insertText(_ string: Any, replacementRange: NSRange) {
        guard let doc = document else { return }
        if replacementRange.location != NSNotFound {
            _ = doc.selectSurrounding(anchor: UInt32(replacementRange.location), cursor: UInt32(NSMaxRange(replacementRange)))
        }
        doc.setPreedit(text: "", cursor: 0)
        handle(doc.commit(text: text(string)))
        scrollToCaret()
    }

    func setMarkedText(_ string: Any, selectedRange: NSRange, replacementRange: NSRange) {
        guard let doc = document else { return }
        if replacementRange.location != NSNotFound {
            _ = doc.selectSurrounding(anchor: UInt32(replacementRange.location), cursor: UInt32(NSMaxRange(replacementRange)))
        }
        doc.setPreedit(text: text(string), cursor: UInt32(selectedRange.location))
        needsDisplay = true
    }

    func unmarkText() {
        guard let doc = document, let p = doc.preedit() else { return }
        doc.setPreedit(text: "", cursor: 0)
        if !p.text.isEmpty { handle(doc.commit(text: p.text)) }
    }

    func selectedRange() -> NSRange {
        guard let s = document?.surrounding() else { return NSRange(location: NSNotFound, length: 0) }
        let a = Int(min(s.cursor, s.anchor)), b = Int(max(s.cursor, s.anchor))
        return NSRange(location: a, length: b - a)
    }

    func markedRange() -> NSRange {
        guard let doc = document, let p = doc.preedit(), let s = doc.surrounding() else {
            return NSRange(location: NSNotFound, length: 0)
        }
        return NSRange(location: Int(s.cursor), length: p.text.utf16.count)
    }

    func hasMarkedText() -> Bool { document?.preedit() != nil }

    func attributedSubstring(forProposedRange range: NSRange, actualRange: NSRangePointer?) -> NSAttributedString? {
        guard let s = document?.surrounding() else { return nil }
        let ns = s.text as NSString
        let r = NSIntersectionRange(range, NSRange(location: 0, length: ns.length))
        actualRange?.pointee = r
        return NSAttributedString(string: ns.substring(with: r))
    }

    func validAttributesForMarkedText() -> [NSAttributedString.Key] { [] }

    func firstRect(forCharacterRange range: NSRange, actualRange: NSRangePointer?) -> NSRect {
        guard let c = document?.caretRect(), let window else { return .zero }
        return window.convertToScreen(convert(c.cg, to: nil))
    }

    func characterIndex(for point: NSPoint) -> Int { NSNotFound }

    override func doCommand(by selector: Selector) {
        // Keys the input method hands back unhandled.
        let name: String?
        switch selector {
        case #selector(insertNewline(_:)): name = "Enter"
        case #selector(insertTab(_:)): name = "Tab"
        case #selector(deleteBackward(_:)): name = "Backspace"
        case #selector(deleteForward(_:)): name = "Delete"
        default: name = nil
        }
        if let name { handle(document?.key(key: KeyEvent(name: name, ctrl: false, shift: false, alt: false))) }
    }

    // ----- accessibility -----

    override func isAccessibilityElement() -> Bool { true }
    override func accessibilityRole() -> NSAccessibility.Role? { .textArea }
    override func accessibilityLabel() -> String? { "Document" }
    override func accessibilityValue() -> Any? { document?.accessibleText().text }

    override func accessibilitySelectedTextRange() -> NSRange {
        guard let a = document?.accessibleText() else { return NSRange(location: 0, length: 0) }
        let lo = Int(min(a.caret, a.anchor)), hi = Int(max(a.caret, a.anchor))
        return NSRange(location: lo, length: hi - lo)
    }

    override func accessibilityNumberOfCharacters() -> Int { (document?.accessibleText().text as NSString?)?.length ?? 0 }
}

/// The scroll view that tells the pages its size, so they lay out for the window's width.
public final class DocumentScrollView: NSScrollView {
    override public func tile() {
        super.tile()
        (documentView as? MacDocumentView)?.viewportChanged(contentSize)
    }
}

/// The pages in a SwiftUI window.
public struct DocumentCanvas: NSViewRepresentable {
    @ObservedObject var model: WriterModel

    public init(model: WriterModel) { self.model = model }

    public func makeNSView(context: Context) -> DocumentScrollView {
        let scroll = DocumentScrollView()
        scroll.hasVerticalScroller = true
        scroll.hasHorizontalScroller = true
        scroll.autohidesScrollers = true
        scroll.backgroundColor = .underPageBackgroundColor
        let view = MacDocumentView()
        view.onCommand = { model.invoke($0) }
        scroll.documentView = view
        DispatchQueue.main.async { view.window?.makeFirstResponder(view) }
        return scroll
    }

    public func updateNSView(_ scroll: DocumentScrollView, context: Context) {
        guard let view = scroll.documentView as? MacDocumentView else { return }
        if view.session !== model.session {
            view.session = model.session
            view.viewportChanged(scroll.contentSize)
        }
        _ = model.state.generation
        view.refresh()
    }
}
#endif
