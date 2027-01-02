#if os(iOS)
import RsoFfi
import RsoShell
import SwiftUI
import UIKit
import os

/// A place in the caret's paragraph, in UTF-16 units: the text the keyboard sees.
final class ParagraphPosition: UITextPosition {
    let offset: Int
    init(_ offset: Int) { self.offset = offset }
}

final class ParagraphRange: UITextRange {
    let lo: ParagraphPosition
    let hi: ParagraphPosition
    init(_ a: Int, _ b: Int) {
        lo = ParagraphPosition(min(a, b))
        hi = ParagraphPosition(max(a, b))
    }
    override var start: UITextPosition { lo }
    override var end: UITextPosition { hi }
    override var isEmpty: Bool { lo.offset == hi.offset }
}

/// The pages on an iPhone or iPad. Reading comes first: while reading, touches only scroll and
/// pinch-zoom. While editing, a tap places the caret, a double tap or long press selects a word
/// (keep the finger down to extend it), the handles drag the selection's ends, and the keyboard
/// types through UITextInput, so autocorrect, dictation and Japanese input work.
final class PagesView: UIView, UITextInput {
    /// What the keyboard sends, by length only; CI prints it when the screen tests fail.
    private static let log = Logger(subsystem: "org.appthere.rso.writer", category: "keyboard")
    var session: WriterSession?
    var onCommand: (String) -> Void = { _ in }
    var editing = false { didSet { setNeedsDisplay() } }
    var accessory: UIView?
    /// Where the visible area starts in the document: the scroll view's offset.
    var origin: CGPoint = .zero { didSet { setNeedsDisplay() } }
    private let pages = PageImages()
    var document: Document? { session.flatMap { $0.isClosed ? nil : $0.document } }

    override init(frame: CGRect) {
        super.init(frame: frame)
        isOpaque = false
        isAccessibilityElement = true
        accessibilityLabel = "Document"
        accessibilityIdentifier = "document"
    }

    required init?(coder: NSCoder) { fatalError("not from a storyboard") }

    override var canBecomeFirstResponder: Bool { editing }

    @discardableResult
    override func becomeFirstResponder() -> Bool {
        let became = super.becomeFirstResponder()
        Self.log.notice("becomeFirstResponder: \(became), document \(self.document != nil)")
        return became
    }

    @discardableResult
    override func resignFirstResponder() -> Bool {
        let resigned = super.resignFirstResponder()
        Self.log.notice("resignFirstResponder: \(resigned)")
        return resigned
    }
    override var inputAccessoryView: UIView? { accessory }

    func toDocument(_ p: CGPoint) -> CGPoint { CGPoint(x: p.x + origin.x, y: p.y + origin.y) }
    func toView(_ r: CGRect) -> CGRect { r.offsetBy(dx: -origin.x, dy: -origin.y) }

    // ----- drawing -----

    override func draw(_ rect: CGRect) {
        guard let doc = document else { return }
        let scale = Double(window?.screen.scale ?? 2)
        for (i, page) in doc.pageRects().enumerated() {
            let r = toView(page.cg)
            guard r.intersects(rect) else { continue }
            UIColor.black.withAlphaComponent(0.15).setFill()
            UIRectFill(r.offsetBy(dx: 2, dy: 2))
            if let image = pages.image(doc, page: UInt32(i), scale: scale) {
                UIImage(cgImage: image).draw(in: r)
            }
        }
        let selection = doc.selectionRects().map { toView($0.cg) }
        UIColor.tintColor.withAlphaComponent(0.3).setFill()
        selection.forEach { UIRectFillUsingBlendMode($0, .normal) }
        guard editing else { return }
        if selection.isEmpty, let c = doc.caretRect() {
            UIColor.tintColor.setFill()
            UIRectFill(CGRect(x: c.x - origin.x, y: c.y - origin.y, width: 2, height: c.height))
        } else if let ends = handles(selection) {
            UIColor.tintColor.setFill()
            for p in [ends.0, ends.1] { UIBezierPath(ovalIn: CGRect(x: p.x - 8, y: p.y, width: 16, height: 16)).fill() }
        }
    }

    /// The selection's two ends on screen: the bottom-left of the first rectangle and the
    /// bottom-right of the last.
    func handles(_ selection: [CGRect]) -> (CGPoint, CGPoint)? {
        guard let first = selection.first, let last = selection.last else { return nil }
        return (CGPoint(x: first.minX, y: first.maxY), CGPoint(x: last.maxX, y: last.maxY))
    }

    /// The caret's paragraph as the keyboard last saw it.
    private var seen: Surrounding?

    /// Tells the keyboard about a change it didn't make (a toolbar button, undo), and nothing
    /// while it composes, so autocorrect and marked text aren't reset under it.
    func syncKeyboard() {
        guard let doc = document, doc.preedit() == nil else { return }
        if doc.surrounding() != seen { externalChange() }
    }

    /// The document changed outside the keyboard (a tap, a menu, a button): tell it.
    func externalChange() {
        seen = document?.surrounding()
        inputDelegate?.selectionWillChange(self)
        inputDelegate?.textWillChange(self)
        setNeedsDisplay()
        inputDelegate?.textDidChange(self)
        inputDelegate?.selectionDidChange(self)
        UIAccessibility.post(notification: .layoutChanged, argument: self)
    }

    func handle(_ outcome: Outcome?) {
        if case let .invoke(command) = outcome { onCommand(command) }
        seen = document?.surrounding()
        setNeedsDisplay()
    }

    // ----- keyboard: UIKeyInput -----

    var hasText: Bool { true }

    func insertText(_ text: String) {
        guard let doc = document else {
            Self.log.notice("insertText(\(text.count)) with no document")
            return
        }
        doc.setPreedit(text: "", cursor: 0)
        // The keyboard sends Return as a newline; the document takes it as the Enter key.
        let outcome = text == "\n"
            ? doc.key(key: KeyEvent(name: "Enter", ctrl: false, shift: false, alt: false))
            : doc.commit(text: text)
        Self.log.notice("insertText(\(text.count)): \(String(describing: outcome), privacy: .public), paragraph now \(doc.surrounding()?.text.count ?? -1)")
        handle(outcome)
        (superview as? DocumentScrollView)?.scrollToCaret()
    }

    func deleteBackward() {
        Self.log.notice("deleteBackward")
        handle(document?.key(key: KeyEvent(name: "Backspace", ctrl: false, shift: false, alt: false)))
    }

    var autocapitalizationType: UITextAutocapitalizationType = .sentences
    var autocorrectionType: UITextAutocorrectionType = .default
    var spellCheckingType: UITextSpellCheckingType = .default
    var keyboardType: UIKeyboardType = .default

    // ----- keyboard: UITextInput, over the caret's paragraph -----

    private var paragraph: String { document?.surrounding()?.text ?? "" }
    private var length: Int { paragraph.utf16.count + (document?.preedit()?.text.utf16.count ?? 0) }

    func text(in range: UITextRange) -> String? {
        guard let r = range as? ParagraphRange else { return nil }
        let ns = paragraph as NSString
        let lo = min(r.lo.offset, ns.length), hi = min(r.hi.offset, ns.length)
        return ns.substring(with: NSRange(location: lo, length: hi - lo))
    }

    func replace(_ range: UITextRange, withText text: String) {
        Self.log.notice("replace(\(text.count))")
        guard let doc = document, let r = range as? ParagraphRange else { return }
        _ = doc.selectSurrounding(anchor: UInt32(r.lo.offset), cursor: UInt32(r.hi.offset))
        handle(doc.commit(text: text))
    }

    var selectedTextRange: UITextRange? {
        get {
            guard let s = document?.surrounding() else { return nil }
            return ParagraphRange(Int(s.anchor), Int(s.cursor))
        }
        set {
            guard let r = newValue as? ParagraphRange else { return }
            _ = document?.selectSurrounding(anchor: UInt32(r.lo.offset), cursor: UInt32(r.hi.offset))
            seen = document?.surrounding()
            setNeedsDisplay()
        }
    }

    var markedTextRange: UITextRange? {
        guard let doc = document, let p = doc.preedit(), let s = doc.surrounding() else { return nil }
        return ParagraphRange(Int(s.cursor), Int(s.cursor) + p.text.utf16.count)
    }

    var markedTextStyle: [NSAttributedString.Key: Any]?

    func setMarkedText(_ markedText: String?, selectedRange: NSRange) {
        Self.log.notice("setMarkedText(\(markedText?.count ?? 0))")
        document?.setPreedit(text: markedText ?? "", cursor: UInt32(max(0, selectedRange.location)))
        seen = document?.surrounding()
        setNeedsDisplay()
    }

    func unmarkText() {
        guard let doc = document, let p = doc.preedit() else { return }
        doc.setPreedit(text: "", cursor: 0)
        if !p.text.isEmpty { handle(doc.commit(text: p.text)) }
    }

    var beginningOfDocument: UITextPosition { ParagraphPosition(0) }
    var endOfDocument: UITextPosition { ParagraphPosition(length) }

    func textRange(from fromPosition: UITextPosition, to toPosition: UITextPosition) -> UITextRange? {
        guard let a = fromPosition as? ParagraphPosition, let b = toPosition as? ParagraphPosition else { return nil }
        return ParagraphRange(a.offset, b.offset)
    }

    func position(from position: UITextPosition, offset: Int) -> UITextPosition? {
        guard let p = position as? ParagraphPosition else { return nil }
        let o = p.offset + offset
        return (0...length).contains(o) ? ParagraphPosition(o) : nil
    }

    func position(from position: UITextPosition, in direction: UITextLayoutDirection, offset: Int) -> UITextPosition? {
        switch direction {
        case .left: return self.position(from: position, offset: -offset)
        case .right: return self.position(from: position, offset: offset)
        default: return nil
        }
    }

    func compare(_ position: UITextPosition, to other: UITextPosition) -> ComparisonResult {
        guard let a = position as? ParagraphPosition, let b = other as? ParagraphPosition else { return .orderedSame }
        return a.offset < b.offset ? .orderedAscending : a.offset > b.offset ? .orderedDescending : .orderedSame
    }

    func offset(from: UITextPosition, to toPosition: UITextPosition) -> Int {
        guard let a = from as? ParagraphPosition, let b = toPosition as? ParagraphPosition else { return 0 }
        return b.offset - a.offset
    }

    weak var inputDelegate: UITextInputDelegate?
    lazy var tokenizer: UITextInputTokenizer = UITextInputStringTokenizer(textInput: self)

    func position(within range: UITextRange, farthestIn direction: UITextLayoutDirection) -> UITextPosition? {
        switch direction {
        case .left, .up: return range.start
        default: return range.end
        }
    }

    func characterRange(byExtending position: UITextPosition, in direction: UITextLayoutDirection) -> UITextRange? {
        guard let p = position as? ParagraphPosition else { return nil }
        switch direction {
        case .left, .up: return ParagraphRange(0, p.offset)
        default: return ParagraphRange(p.offset, length)
        }
    }

    func baseWritingDirection(for position: UITextPosition, in direction: UITextStorageDirection) -> NSWritingDirection { .natural }
    func setBaseWritingDirection(_ writingDirection: NSWritingDirection, for range: UITextRange) {}

    private var caret: CGRect {
        guard let c = document?.caretRect() else { return .zero }
        return toView(c.cg)
    }

    func firstRect(for range: UITextRange) -> CGRect { caret }
    func caretRect(for position: UITextPosition) -> CGRect { caret }
    func selectionRects(for range: UITextRange) -> [UITextSelectionRect] { [] }
    func closestPosition(to point: CGPoint) -> UITextPosition? { selectedTextRange?.end }
    func closestPosition(to point: CGPoint, within range: UITextRange) -> UITextPosition? { range.start }
    func characterRange(at point: CGPoint) -> UITextRange? { nil }

    // ----- hardware keyboards -----

    override func pressesBegan(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
        var unhandled = Set<UIPress>()
        for press in presses {
            guard let key = press.key, let doc = document else { unhandled.insert(press); continue }
            let flags = key.modifierFlags
            let name = Keys.hidName(usage: key.keyCode.rawValue) ?? Keys.characterName(key.charactersIgnoringModifiers)
            if let k = Keys.forDocument(name: name, command: flags.contains(.command) || flags.contains(.control),
                                        shift: flags.contains(.shift), option: flags.contains(.alternate)),
               doc.preedit() == nil, editing || k.ctrl || ["Up", "Down", "PageUp", "PageDown"].contains(k.name),
               !(k.name == "Enter" || k.name == "Backspace") || !isFirstResponder {
                handle(doc.key(key: k))
                externalChange()
            } else {
                unhandled.insert(press)
            }
        }
        if !unhandled.isEmpty { super.pressesBegan(unhandled, with: event) }
    }

    // ----- accessibility -----

    override var accessibilityValue: String? {
        get { document?.accessibleText().text }
        set {}
    }

    override var accessibilityTraits: UIAccessibilityTraits {
        get { editing ? [.allowsDirectInteraction] : [.staticText] }
        set {}
    }
}

/// Scrolls the pages and passes them touches: they draw only what's visible, at the offset.
public final class DocumentScrollView: UIScrollView {
    let pagesView = PagesView(frame: .zero)
    private var drag: Drag = .none
    private var handlePan: UIPanGestureRecognizer!
    private enum Drag { case none, select, start, end }
    private var lastWidth: CGFloat = 0

    override public init(frame: CGRect) {
        super.init(frame: frame)
        backgroundColor = .systemGray5
        addSubview(pagesView)
        alwaysBounceVertical = true

        let tap = UITapGestureRecognizer(target: self, action: #selector(tapped(_:)))
        let double = UITapGestureRecognizer(target: self, action: #selector(doubleTapped(_:)))
        double.numberOfTapsRequired = 2
        tap.require(toFail: double)
        let long = UILongPressGestureRecognizer(target: self, action: #selector(longPressed(_:)))
        let handle = UIPanGestureRecognizer(target: self, action: #selector(panned(_:)))
        handlePan = handle
        let pinch = UIPinchGestureRecognizer(target: self, action: #selector(pinched(_:)))
        [tap, double, long, handle, pinch].forEach(addGestureRecognizer)
        panGestureRecognizer.require(toFail: handle)
    }

    public required init?(coder: NSCoder) { fatalError("not from a storyboard") }

    private var doc: Document? { pagesView.document }

    override public func layoutSubviews() {
        super.layoutSubviews()
        if bounds.width != lastWidth, let doc {
            lastWidth = bounds.width
            doc.setViewport(width: bounds.width, height: bounds.height)
        }
        if let doc {
            let size = doc.contentSize()
            contentSize = CGSize(width: max(size.width, bounds.width), height: size.height)
        }
        pagesView.frame = bounds
        pagesView.origin = bounds.origin
    }

    func refresh() {
        lastWidth = 0
        setNeedsLayout()
        pagesView.setNeedsDisplay()
    }

    func scrollToCaret() {
        guard let c = doc?.caretRect() else { return }
        scrollRectToVisible(c.cg.insetBy(dx: 0, dy: -24), animated: false)
    }

    private func point(_ g: UIGestureRecognizer) -> CGPoint { pagesView.toDocument(g.location(in: pagesView)) }

    @objc private func tapped(_ g: UITapGestureRecognizer) {
        guard pagesView.editing else { return }
        pagesView.handle(doc?.click(x: point(g).x, y: point(g).y, clicks: 1, extend: false))
        pagesView.becomeFirstResponder()
        pagesView.externalChange()
    }

    @objc private func doubleTapped(_ g: UITapGestureRecognizer) {
        guard pagesView.editing else { return }
        pagesView.handle(doc?.click(x: point(g).x, y: point(g).y, clicks: 2, extend: false))
        pagesView.externalChange()
    }

    @objc private func longPressed(_ g: UILongPressGestureRecognizer) {
        guard pagesView.editing, let doc else { return }
        let p = point(g)
        switch g.state {
        case .began:
            UIImpactFeedbackGenerator(style: .medium).impactOccurred()
            pagesView.handle(doc.click(x: p.x, y: p.y, clicks: 2, extend: false))
        case .changed:
            pagesView.handle(doc.drag(x: p.x, y: p.y))
        default:
            pagesView.externalChange()
        }
    }

    /// Which selection handle a touch grabs, if any.
    private func grabbed(_ at: CGPoint) -> Drag {
        guard pagesView.editing, let doc,
              let ends = pagesView.handles(doc.selectionRects().map { pagesView.toView($0.cg) }) else { return .none }
        let near = { (p: CGPoint) in hypot(at.x - p.x, at.y - p.y - 8) < 28 }
        return near(ends.1) ? .end : near(ends.0) ? .start : .none
    }

    override public func gestureRecognizerShouldBegin(_ g: UIGestureRecognizer) -> Bool {
        guard g === handlePan else { return super.gestureRecognizerShouldBegin(g) }
        drag = grabbed(g.location(in: pagesView))
        return drag != .none
    }

    @objc private func panned(_ g: UIPanGestureRecognizer) {
        guard let doc else { return }
        // Above the finger, so the text being selected isn't under it.
        var p = point(g)
        p.y -= 20
        switch g.state {
        case .began where drag == .start:
            // Anchor at the selection's end, so moving the start extends from there.
            if let last = doc.selectionRects().last {
                _ = doc.click(x: last.x + last.width - 1, y: last.y + last.height / 2, clicks: 1, extend: false)
            }
            fallthrough
        case .began, .changed:
            pagesView.handle(doc.click(x: p.x, y: p.y, clicks: 1, extend: true))
        default:
            drag = .none
            pagesView.externalChange()
        }
    }

    @objc private func pinched(_ g: UIPinchGestureRecognizer) {
        guard let doc, g.state == .changed else { return }
        doc.setZoom(zoom: min(5, max(0.25, doc.zoom() * Double(g.scale))))
        g.scale = 1
        refresh()
    }
}

/// The pages in a SwiftUI view, with the compact formatting bar above the keyboard.
public struct DocumentCanvas: UIViewRepresentable {
    @ObservedObject var model: WriterModel

    public init(model: WriterModel) { self.model = model }

    public func makeCoordinator() -> UIHostingController<MobileBar> {
        let bar = UIHostingController(rootView: MobileBar(model: model))
        bar.view.frame = CGRect(x: 0, y: 0, width: 320, height: 44)
        bar.view.autoresizingMask = [.flexibleWidth]
        return bar
    }

    public func makeUIView(context: Context) -> DocumentScrollView {
        let scroll = DocumentScrollView()
        scroll.pagesView.onCommand = { model.invoke($0) }
        scroll.pagesView.accessory = context.coordinator.view
        return scroll
    }

    public func updateUIView(_ scroll: DocumentScrollView, context: Context) {
        let pages = scroll.pagesView
        if pages.session !== model.session {
            pages.session = model.session
            scroll.contentOffset = .zero
        }
        if pages.editing != model.editing {
            pages.editing = model.editing
            if model.editing { pages.becomeFirstResponder() } else { pages.resignFirstResponder() }
        }
        _ = model.state.generation
        scroll.refresh()
        pages.syncKeyboard()
    }
}

/// The compact formatting bar: undo, the character styles, lists and alignment.
public struct MobileBar: View {
    @ObservedObject var model: WriterModel
    private let tools = mobileToolbar().tools

    public init(model: WriterModel) { self.model = model }

    public var body: some View {
        ToolRow(tools: tools, state: model.state, invoke: model.invoke)
            .frame(maxWidth: .infinity)
            .background(.bar)
            .accessibilityIdentifier("formatting-bar")
    }
}
#endif
