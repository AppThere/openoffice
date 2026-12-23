import RsoFfi

/// Keys in the document's terms, as the GTK, Windows and Android shells map theirs. On Apple
/// keyboards Command plays Ctrl's part, so Command+B is the document's Ctrl+B.
public enum Keys {
    /// A Mac virtual key code (`kVK_*`), for keys that aren't characters.
    public static func macName(keyCode: UInt16) -> String? {
        switch keyCode {
        case 123: return "Left"
        case 124: return "Right"
        case 125: return "Down"
        case 126: return "Up"
        case 115: return "Home"
        case 119: return "End"
        case 116: return "PageUp"
        case 121: return "PageDown"
        case 36, 76: return "Enter"
        case 51: return "Backspace"
        case 117: return "Delete"
        case 114: return "Insert"
        case 53: return "Escape"
        case 48: return "Tab"
        case 49: return "Space"
        case 122: return "F1"
        case 120: return "F2"
        case 99: return "F3"
        case 118: return "F4"
        case 96: return "F5"
        case 97: return "F6"
        case 98: return "F7"
        case 100: return "F8"
        case 101: return "F9"
        case 109: return "F10"
        case 103: return "F11"
        case 111: return "F12"
        default: return nil
        }
    }

    /// A USB HID usage (`UIKeyboardHIDUsage`), for hardware keyboards on an iPad or iPhone.
    public static func hidName(usage: Int) -> String? {
        switch usage {
        case 0x50: return "Left"
        case 0x4F: return "Right"
        case 0x51: return "Down"
        case 0x52: return "Up"
        case 0x4A: return "Home"
        case 0x4D: return "End"
        case 0x4B: return "PageUp"
        case 0x4E: return "PageDown"
        case 0x28, 0x58: return "Enter"
        case 0x2A: return "Backspace"
        case 0x4C: return "Delete"
        case 0x29: return "Escape"
        case 0x2B: return "Tab"
        case 0x2C: return "Space"
        case 0x3A...0x45: return "F\(usage - 0x39)"
        default: return nil
        }
    }

    /// A character key's name: "+" for = and +, so Command+= zooms as Ctrl++ does.
    public static func characterName(_ chars: String) -> String? {
        guard chars.count == 1, let c = chars.lowercased().first else { return nil }
        if c == "=" || c == "+" { return "+" }
        if c == "_" { return "-" }
        return String(c)
    }

    /// The key event for the document, or nil when it's left to text input: a character typed
    /// without Command or Control goes through the input method, so composition works. Option
    /// with a letter types an accented or special character on Apple keyboards, so it goes there too.
    public static func forDocument(name: String?, command: Bool, shift: Bool, option: Bool) -> KeyEvent? {
        guard let name else { return nil }
        let typed = name.count == 1 || name == "Space"
        if typed && !command { return nil }
        return KeyEvent(name: name, ctrl: command, shift: shift, alt: option)
    }

    /// A shortcut as Apple menus show it: `Ctrl+Shift+S` reads `⇧⌘S`.
    public static func display(_ shortcut: String) -> String {
        var parts = shortcut.components(separatedBy: "+")
        if shortcut.hasSuffix("++") { parts = Array(parts.dropLast(2)) + ["+"] }
        guard let key = parts.popLast() else { return shortcut }
        var marks = ""
        if parts.contains("Alt") { marks = "⌥" + marks }
        if parts.contains("Shift") { marks += "⇧" }
        if parts.contains("Ctrl") { marks += "⌘" }
        let shown: String
        switch key {
        case "plus": shown = "+"
        case "minus": shown = "-"
        case "Left": shown = "←"
        case "Right": shown = "→"
        case "Up": shown = "↑"
        case "Down": shown = "↓"
        case "Return", "Enter": shown = "↩"
        case "Delete": shown = "⌦"
        case "Backspace": shown = "⌫"
        case "Tab": shown = "⇥"
        case "Escape": shown = "⎋"
        default: shown = key.count == 1 ? key.uppercased() : key
        }
        return marks + shown
    }
}
