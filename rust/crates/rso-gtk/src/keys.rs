//! GDK keys in the view model's terms, and shortcuts written as GTK accelerators for menus.

use gtk::gdk;
use rso_ui_model::view::Key;

/// The key the view model knows for a GDK key and modifiers.
pub fn key_from(keyval: gdk::Key, state: gdk::ModifierType) -> Option<Key> {
    use gdk::Key as K;
    let name: String = match keyval {
        K::Left | K::KP_Left => "Left".into(),
        K::Right | K::KP_Right => "Right".into(),
        K::Up | K::KP_Up => "Up".into(),
        K::Down | K::KP_Down => "Down".into(),
        K::Home | K::KP_Home => "Home".into(),
        K::End | K::KP_End => "End".into(),
        K::Page_Up | K::KP_Page_Up => "PageUp".into(),
        K::Page_Down | K::KP_Page_Down => "PageDown".into(),
        K::Return | K::KP_Enter | K::ISO_Enter => "Enter".into(),
        K::BackSpace => "Backspace".into(),
        K::Delete | K::KP_Delete => "Delete".into(),
        K::Tab | K::ISO_Left_Tab | K::KP_Tab => "Tab".into(),
        K::space | K::KP_Space => "Space".into(),
        // Shifted punctuation on common layouts, named by the key itself.
        K::underscore | K::KP_Subtract => "-".into(),
        K::equal | K::KP_Add => "+".into(),
        k => {
            let n = k.name()?;
            if n.len() > 1 && n.starts_with('F') && n[1..].parse::<u8>().is_ok() {
                n.to_string()
            } else {
                k.to_lower().to_unicode()?.to_string()
            }
        }
    };
    Some(Key {
        name,
        ctrl: state.contains(gdk::ModifierType::CONTROL_MASK),
        shift: state.contains(gdk::ModifierType::SHIFT_MASK),
        alt: state.contains(gdk::ModifierType::ALT_MASK),
    })
}

/// A shortcut such as `Ctrl+Shift+Left` as a GTK accelerator, `<Control><Shift>Left`.
pub fn accel(shortcut: &str) -> Option<String> {
    let k = Key::parse(shortcut)?;
    let mut s = String::new();
    if k.ctrl {
        s.push_str("<Control>");
    }
    if k.shift {
        s.push_str("<Shift>");
    }
    if k.alt {
        s.push_str("<Alt>");
    }
    let name = match k.name.as_str() {
        "Enter" => "Return",
        "Backspace" => "BackSpace",
        "PageUp" => "Page_Up",
        "PageDown" => "Page_Down",
        "Space" => "space",
        "]" => "bracketright",
        "[" => "bracketleft",
        "-" => "minus",
        "+" => "plus",
        "/" => "slash",
        n => n,
    };
    if name.chars().count() == 1 {
        s.push_str(&name.to_lowercase());
    } else {
        s.push_str(name);
    }
    Some(s)
}

/// A symbolic icon from the freedesktop and Adwaita themes for a neutral icon key.
pub fn icon_name(key: &str) -> Option<&'static str> {
    Some(match key {
        "document-new" => "document-new-symbolic",
        "document-open" => "document-open-symbolic",
        "document-save" => "document-save-symbolic",
        "document-save-as" => "document-save-as-symbolic",
        "export-pdf" => "x-office-document-symbolic",
        "edit-cut" => "edit-cut-symbolic",
        "edit-copy" => "edit-copy-symbolic",
        "edit-paste" => "edit-paste-symbolic",
        "edit-undo" => "edit-undo-symbolic",
        "edit-redo" => "edit-redo-symbolic",
        "edit-find-replace" => "edit-find-replace-symbolic",
        "insert-link" => "insert-link-symbolic",
        "insert-table" => "view-grid-symbolic",
        "format-text-bold" => "format-text-bold-symbolic",
        "format-text-italic" => "format-text-italic-symbolic",
        "format-text-underline" => "format-text-underline-symbolic",
        "format-text-strikethrough" => "format-text-strikethrough-symbolic",
        "format-justify-left" => "format-justify-left-symbolic",
        "format-justify-center" => "format-justify-center-symbolic",
        "format-justify-right" => "format-justify-right-symbolic",
        "format-justify-fill" => "format-justify-fill-symbolic",
        "format-indent-less" => "format-indent-less-symbolic",
        "format-indent-more" => "format-indent-more-symbolic",
        "list-bullets" => "view-list-bullet-symbolic",
        "list-numbering" => "view-list-ordered-symbolic",
        "zoom-in" => "zoom-in-symbolic",
        "zoom-out" => "zoom-out-symbolic",
        _ => return None,
    })
}
