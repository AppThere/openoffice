using AppThere.Rso.Ffi;

namespace AppThere.Rso.Shell;

/// Windows virtual keys in the document's terms, as the GTK shell maps GDK keys
/// (`rso-gtk/src/keys.rs`). The numbers are `Windows.System.VirtualKey` values, which are the
/// Win32 `VK_` codes, so this needs no WinUI reference.
public static class Keys
{
    /// The document's name for a key, or null for a modifier or a key it has no use for.
    public static string? Name(int vk) => vk switch
    {
        0x25 or 0x64 => "Left",
        0x27 or 0x66 => "Right",
        0x26 or 0x68 => "Up",
        0x28 or 0x62 => "Down",
        0x24 => "Home",
        0x23 => "End",
        0x21 => "PageUp",
        0x22 => "PageDown",
        0x0D => "Enter",
        0x08 => "Backspace",
        0x2E => "Delete",
        0x2D => "Insert",
        0x1B => "Escape",
        0x09 => "Tab",
        0x20 => "Space",
        // The "=+" key and the keypad's plus are both "+", so Ctrl+= zooms as Ctrl++ does.
        0xBB or 0x6B => "+",
        0xBD or 0x6D => "-",
        0xBC => ",",
        0xBE => ".",
        0xBF => "/",
        0xBA => ";",
        0xDE => "'",
        0xC0 => "`",
        0xDB => "[",
        0xDC => "\\",
        0xDD => "]",
        >= 0x41 and <= 0x5A => ((char)('a' + vk - 0x41)).ToString(),
        >= 0x30 and <= 0x39 => ((char)('0' + vk - 0x30)).ToString(),
        >= 0x60 and <= 0x69 => ((char)('0' + vk - 0x60)).ToString(),
        >= 0x70 and <= 0x87 => $"F{vk - 0x6F}",
        _ => null,
    };

    /// The key event to send the document from a key press, or null when the key is left to
    /// text input: a character typed with no Ctrl or Alt goes through the IME instead, so dead
    /// keys and composition work.
    public static KeyEvent? ForDocument(int vk, bool ctrl, bool shift, bool alt)
    {
        var name = Name(vk);
        if (name is null)
        {
            return null;
        }
        bool typed = name.Length == 1 || name == "Space";
        if (typed && !ctrl && !alt)
        {
            return null;
        }
        return new KeyEvent(name, ctrl, shift, alt);
    }

    /// A shortcut as a menu shows it: `Ctrl+plus` reads `Ctrl++`.
    public static string Display(string shortcut)
    {
        var parts = shortcut.Split('+');
        var last = parts[^1] switch
        {
            "plus" => "+",
            "minus" => "-",
            "Return" => "Enter",
            var n => n.Length == 1 ? n.ToUpperInvariant() : n,
        };
        // "Ctrl++" written out by AOO as "Ctrl+" and an empty last part.
        if (shortcut.EndsWith("++", StringComparison.Ordinal))
        {
            return shortcut;
        }
        parts[^1] = last;
        return string.Join('+', parts);
    }
}
