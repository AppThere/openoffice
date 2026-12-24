import RsoFfi
import RsoShell
import SwiftUI

/// SF Symbols for the UI model's neutral icon keys; a key with none shows its label.
enum ToolIcons {
    static func symbol(_ item: UiItem) -> String? {
        if item.command == "writer.list.numbering" { return "list.number" }
        switch item.icon ?? "" {
        case "document-new": return "doc.badge.plus"
        case "document-open": return "folder"
        case "document-save": return "square.and.arrow.down"
        case "document-save-as": return "square.and.arrow.down.on.square"
        case "export-pdf": return "doc.richtext"
        case "edit-cut": return "scissors"
        case "edit-copy": return "doc.on.doc"
        case "edit-paste": return "doc.on.clipboard"
        case "edit-undo": return "arrow.uturn.backward"
        case "edit-redo": return "arrow.uturn.forward"
        case "edit-find-replace": return "magnifyingglass"
        case "insert-link": return "link"
        case "format-text-bold": return "bold"
        case "format-text-italic": return "italic"
        case "format-text-underline": return "underline"
        case "format-justify-left": return "text.alignleft"
        case "format-justify-center": return "text.aligncenter"
        case "format-justify-right": return "text.alignright"
        case "list-bullets": return "list.bullet"
        case "zoom-in": return "plus.magnifyingglass"
        case "zoom-out": return "minus.magnifyingglass"
        default: return nil
        }
    }
}

/// A toolbar button: a toggle shows its state, as the GTK and Windows bars do.
struct ToolButton: View {
    let item: UiItem
    let state: ShellState
    let invoke: (String) -> Void

    var body: some View {
        let on = item.toggle && state.isChecked(item.command)
        Button { invoke(item.command) } label: {
            if let symbol = ToolIcons.symbol(item) {
                Image(systemName: symbol).frame(minWidth: 28, minHeight: 28)
            } else {
                Text(item.plainLabel).font(.callout)
            }
        }
        .buttonStyle(.borderless)
        .padding(4)
        .background(on ? Color.accentColor.opacity(0.2) : .clear, in: RoundedRectangle(cornerRadius: 6))
        .disabled(!state.isEnabled(item.command))
        .help(item.shortcut.map { "\(item.plainLabel) (\(Keys.display($0)))" } ?? item.plainLabel)
        .accessibilityLabel(item.plainLabel)
        .accessibilityAddTraits(on ? .isSelected : [])
        .accessibilityIdentifier("tool-\(item.command)")
    }
}

/// A row of tools: the desktop toolbars, or the compact bar on a phone.
struct ToolRow: View {
    let tools: [UiTool]
    let state: ShellState
    let invoke: (String) -> Void
    var boxes: ((BoxKind, String) -> Void)?

    var body: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 2) {
                ForEach(Array(tools.enumerated()), id: \.offset) { _, tool in
                    switch tool {
                    case let .button(item): ToolButton(item: item, state: state, invoke: invoke)
                    case .separator: Divider().frame(height: 20).padding(.horizontal, 4)
                    case .styleBox: box(.style, state.boxes?.style ?? "", width: 140, name: "Paragraph style")
                    case .fontName: box(.fontName, state.boxes?.font ?? "", width: 140, name: "Font")
                    case .fontSize: box(.fontSize, state.boxes.map { Self.size($0.size) } ?? "", width: 48, name: "Size")
                    }
                }
            }
            .padding(.horizontal, 6)
        }
        .frame(height: 36)
    }

    @ViewBuilder
    private func box(_ kind: BoxKind, _ value: String, width: CGFloat, name: String) -> some View {
        if let boxes {
            BoxField(name: name, value: value) { boxes(kind, $0) }.frame(width: width)
        }
    }

    static func size(_ s: Double) -> String {
        s.truncatingRemainder(dividingBy: 1) == 0 ? String(Int(s)) : String(s)
    }
}

/// A box that applies what's typed on Return.
struct BoxField: View {
    let name: String
    let value: String
    let set: (String) -> Void
    @State private var text = ""

    var body: some View {
        TextField(name, text: $text)
            .textFieldStyle(.roundedBorder)
            .onSubmit { set(text) }
            .onAppear { text = value }
            .onChange(of: value) { _, v in text = v }
            .accessibilityLabel(name)
    }
}

struct StatusLine: View {
    let status: Status

    var body: some View {
        HStack(spacing: 16) {
            Text(StatusText.page(status)).accessibilityIdentifier("status-page")
            Text(StatusText.words(status)).accessibilityIdentifier("status-words")
            Spacer()
            Text(StatusText.zoom(status))
        }
        .font(.caption)
        .padding(.horizontal, 12)
        .padding(.vertical, 4)
    }
}

/// A menu's entries as SwiftUI buttons, submenus and dividers, for the Mac's menu bar and the
/// phone's menu button alike.
struct MenuItems: View {
    let nodes: [MenuNode]
    let state: ShellState
    let invoke: (String) -> Void
    var shortcuts = false

    var body: some View {
        ForEach(nodes) { node in
            let e = node.entry
            switch e.kind {
            case .separator:
                Divider()
            case .submenu:
                Menu(e.plainLabel) { MenuItems(nodes: node.children, state: state, invoke: invoke, shortcuts: shortcuts) }
            case .item:
                if let item = e.item { entry(item, label: e.plainLabel) }
            }
        }
    }

    @ViewBuilder
    private func entry(_ item: UiItem, label: String) -> some View {
        let button = Group {
            if item.toggle {
                Toggle(label, isOn: Binding(get: { state.isChecked(item.command) }, set: { _ in invoke(item.command) }))
            } else {
                Button(label) { invoke(item.command) }
            }
        }
        .disabled(!state.isEnabled(item.command))
        .accessibilityIdentifier("menu-\(item.command)")
        if shortcuts, let s = item.shortcut, let k = Shortcut(s) {
            button.keyboardShortcut(k.key, modifiers: k.modifiers)
        } else {
            button
        }
    }
}

/// A command registry shortcut (`Ctrl+Shift+Left`) as a SwiftUI one, Ctrl as Command.
struct Shortcut {
    let key: KeyEquivalent
    let modifiers: EventModifiers

    init?(_ s: String) {
        var parts = s.components(separatedBy: "+")
        if s.hasSuffix("++") { parts = Array(parts.dropLast(2)) + ["plus"] }
        guard let last = parts.popLast() else { return nil }
        var m: EventModifiers = []
        if parts.contains("Ctrl") { m.insert(.command) }
        if parts.contains("Shift") { m.insert(.shift) }
        if parts.contains("Alt") { m.insert(.option) }
        switch last {
        case "plus": key = "+"
        case "minus": key = "-"
        case "Left": key = .leftArrow
        case "Right": key = .rightArrow
        case "Up": key = .upArrow
        case "Down": key = .downArrow
        case "Home": key = .home
        case "End": key = .end
        case "PageUp": key = .pageUp
        case "PageDown": key = .pageDown
        case "Return", "Enter": key = .return
        case "Delete": key = .deleteForward
        case "Backspace": key = .delete
        case "Tab": key = .tab
        case "Escape": key = .escape
        case "Space": key = .space
        default:
            guard last.count == 1, let c = last.lowercased().first else { return nil }
            key = KeyEquivalent(c)
        }
        modifiers = m
    }
}
