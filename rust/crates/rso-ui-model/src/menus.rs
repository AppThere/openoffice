//! Writer's menu bar and toolbars as data, read from AOO's own UI configuration.
//!
//! AOO describes its menus and toolbars in XML (`sw/uiconfig/swriter/menubar/menubar.xml`,
//! `toolbar/*.xml`) as lists of `.uno:` dispatch names, and their labels in the `officecfg` command
//! files (`GenericCommands.xcu`, `WriterCommands.xcu`). This module reads the same files and keeps
//! each entry whose `.uno:` name a command answers to, so a menu grows as commands are ported, and
//! every front end shows the same menus in its own controls.

use std::collections::HashMap;
use std::sync::OnceLock;

use rso_engine::session::Session;
use rso_engine::writer::writer_registry;
use rso_engine::{CommandSpec, Registry};

const MENUBAR: &str = include_str!("../../../../main/sw/uiconfig/swriter/menubar/menubar.xml");
const STANDARDBAR: &str = include_str!("../../../../main/sw/uiconfig/swriter/toolbar/standardbar.xml");
const TEXTOBJECTBAR: &str = include_str!("../../../../main/sw/uiconfig/swriter/toolbar/textobjectbar.xml");
const GENERIC_COMMANDS: &str =
    include_str!("../../../../main/officecfg/registry/data/org/openoffice/Office/UI/GenericCommands.xcu");
const WRITER_COMMANDS: &str =
    include_str!("../../../../main/officecfg/registry/data/org/openoffice/Office/UI/WriterCommands.xcu");

/// Commands the window itself carries out rather than the document: new, open, close, zoom.
pub const UI_COMMANDS: &[UiCommand] = &[
    UiCommand {
        id: "app.new",
        uno: &[".uno:AddDirect", ".uno:NewDoc"],
        label: "New",
        shortcut: Some("Ctrl+N"),
        toggle: false,
    },
    UiCommand {
        id: "app.open",
        uno: &[".uno:Open"],
        label: "Open...",
        shortcut: Some("Ctrl+O"),
        toggle: false,
    },
    UiCommand {
        id: "app.close",
        uno: &[".uno:CloseDoc"],
        label: "Close",
        shortcut: Some("Ctrl+W"),
        toggle: false,
    },
    UiCommand {
        id: "app.quit",
        uno: &[".uno:Quit"],
        label: "Exit",
        shortcut: Some("Ctrl+Q"),
        toggle: false,
    },
    UiCommand {
        id: "app.about",
        uno: &[".uno:About"],
        label: "About",
        shortcut: None,
        toggle: false,
    },
    UiCommand {
        id: "view.zoom_in",
        uno: &[".uno:ZoomPlus"],
        label: "Zoom In",
        shortcut: Some("Ctrl+plus"),
        toggle: false,
    },
    UiCommand {
        id: "view.zoom_out",
        uno: &[".uno:ZoomMinus"],
        label: "Zoom Out",
        shortcut: Some("Ctrl+minus"),
        toggle: false,
    },
    UiCommand {
        id: "view.zoom",
        uno: &[".uno:Zoom"],
        label: "Zoom...",
        shortcut: None,
        toggle: false,
    },
    UiCommand {
        id: "view.status_bar",
        uno: &[".uno:StatusBarVisible"],
        label: "Status Bar",
        shortcut: None,
        toggle: true,
    },
    UiCommand {
        id: "view.full_screen",
        uno: &[".uno:FullScreen"],
        label: "Full Screen",
        shortcut: Some("Ctrl+Shift+J"),
        toggle: true,
    },
    UiCommand {
        id: "view.zoom_100",
        uno: &[".uno:Zoom100Percent"],
        label: "Zoom 100%",
        shortcut: Some("Ctrl+0"),
        toggle: false,
    },
];

/// A command the window handles itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UiCommand {
    pub id: &'static str,
    /// The `.uno:` names AOO's menus use for it.
    pub uno: &'static [&'static str],
    pub label: &'static str,
    pub shortcut: Option<&'static str>,
    /// Shows on or off (Status Bar, Full Screen).
    pub toggle: bool,
}

/// Menu entries whose AOO dialog name differs from the `.uno:` name of the command that does the
/// same thing here.
const ALIASES: &[(&str, &str)] = &[
    (".uno:Repeat", "writer.edit.repeat"),
    (".uno:HyperlinkDialog", "writer.insert.hyperlink"),
    (".uno:SearchDialog", "writer.edit.find_replace"),
    (".uno:InsertFootnoteDialog", "writer.insert.footnote"),
    (".uno:FontColor", "writer.format.font_color"),
];

/// How a front end gets what a command needs before running it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Invoke {
    /// Run straight away.
    Run,
    /// Ask for the parameters with a form first (see [`crate::forms`]).
    Form(&'static str),
    /// Ask for a file name with the platform's own save dialog; the path goes in `param`.
    SaveFile { param: &'static str, pdf: bool },
    /// Save, asking for a file name first if the document has none yet.
    Save,
    /// Run, then show what the command returned (Word Count).
    Report,
}

/// One menu item or toolbar button.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// The command id: a Writer command or one of [`UI_COMMANDS`].
    pub command: &'static str,
    /// The `.uno:` name the AOO configuration gives it.
    pub uno: String,
    /// The label with its mnemonic marked by `~`, as AOO writes it.
    pub label: String,
    pub shortcut: Option<&'static str>,
    pub invoke: Invoke,
    /// The item shows on or off (Bold, Align Left...).
    pub toggle: bool,
}

impl Item {
    /// The label without its mnemonic mark.
    pub fn plain_label(&self) -> String {
        self.label.replace('~', "")
    }

    /// The label with the mnemonic marked by `_`, as GTK, WinUI and Android write it.
    pub fn underscore_label(&self) -> String {
        self.label.replace('_', "__").replace('~', "_")
    }
}

/// An entry of a menu.
#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
    Item(Item),
    Submenu(Menu),
    Separator,
}

/// A menu or submenu.
#[derive(Clone, Debug, PartialEq)]
pub struct Menu {
    pub uno: String,
    pub label: String,
    pub entries: Vec<Entry>,
}

impl Menu {
    /// Every item of the menu and its submenus, depth first.
    pub fn items(&self) -> Vec<&Item> {
        fn walk<'a>(m: &'a Menu, out: &mut Vec<&'a Item>) {
            for e in &m.entries {
                match e {
                    Entry::Item(i) => out.push(i),
                    Entry::Submenu(s) => walk(s, out),
                    Entry::Separator => {}
                }
            }
        }
        let mut out = Vec::new();
        walk(self, &mut out);
        out
    }

    /// The label with the mnemonic marked by `_`.
    pub fn underscore_label(&self) -> String {
        self.label.replace('_', "__").replace('~', "_")
    }
}

/// A toolbar control.
#[derive(Clone, Debug, PartialEq)]
pub enum Tool {
    Button(Item),
    /// The paragraph style box.
    StyleBox,
    /// The font name box.
    FontName,
    /// The font size box.
    FontSize,
    Separator,
}

/// A toolbar.
#[derive(Clone, Debug, PartialEq)]
pub struct Toolbar {
    pub name: &'static str,
    pub tools: Vec<Tool>,
}

impl Toolbar {
    pub fn items(&self) -> Vec<&Item> {
        self.tools
            .iter()
            .filter_map(|t| match t {
                Tool::Button(i) => Some(i),
                _ => None,
            })
            .collect()
    }
}

/// AOO's configuration files declare a DTD, which roxmltree refuses unless told.
fn parse(src: &str) -> Result<roxmltree::Document<'_>, roxmltree::Error> {
    roxmltree::Document::parse_with_options(
        src,
        roxmltree::ParsingOptions {
            allow_dtd: true,
            ..roxmltree::ParsingOptions::default()
        },
    )
}

/// Labels of `.uno:` names from AOO's command configuration; Writer's own override the generic
/// ones.
pub fn labels() -> &'static HashMap<String, String> {
    static LABELS: OnceLock<HashMap<String, String>> = OnceLock::new();
    LABELS.get_or_init(|| {
        let mut m = HashMap::new();
        for src in [GENERIC_COMMANDS, WRITER_COMMANDS] {
            let doc = parse(src).expect("AOO's command configuration is XML");
            for n in doc.descendants().filter(|n| n.has_tag_name("node")) {
                let Some(name) = n.attribute(("http://openoffice.org/2001/registry", "name")) else {
                    continue;
                };
                if !name.starts_with(".uno:") {
                    continue;
                }
                let label = n
                    .children()
                    .filter(|c| c.has_tag_name("prop"))
                    .find(|c| c.attribute(("http://openoffice.org/2001/registry", "name")) == Some("Label"))
                    .and_then(|p| {
                        p.children().filter(|v| v.has_tag_name("value")).find(|v| {
                            v.attribute(("http://www.w3.org/XML/1998/namespace", "lang"))
                                .is_none_or(|l| l == "en-US")
                        })
                    })
                    .and_then(|v| v.text());
                if let Some(l) = label {
                    m.insert(name.to_string(), l.to_string());
                }
            }
        }
        m
    })
}

/// The command a `.uno:` name stands for here, if any.
pub fn command_for(uno: &str) -> Option<&'static str> {
    if let Some(u) = UI_COMMANDS.iter().find(|u| u.uno.contains(&uno)) {
        return Some(u.id);
    }
    if let Some((_, id)) = ALIASES.iter().find(|(u, _)| *u == uno) {
        return Some(id);
    }
    writer_registry().get(uno).map(|s| s.id)
}

/// Whether a command id is one the window handles itself.
pub fn is_ui_command(id: &str) -> bool {
    UI_COMMANDS.iter().any(|u| u.id == id)
}

/// Whether a command id is a Writer command or one the window handles.
pub fn is_known(id: &str) -> bool {
    UI_COMMANDS.iter().any(|u| u.id == id) || writer_registry().get(id).is_some()
}

/// Commands whose state shows on or off.
pub const TOGGLES: &[&str] = &[
    "writer.format.bold",
    "writer.format.italic",
    "writer.format.underline",
    "writer.format.underline_double",
    "writer.format.strikeout",
    "writer.format.overline",
    "writer.format.shadowed",
    "writer.format.outline",
    "writer.format.superscript",
    "writer.format.subscript",
    "writer.format.align_left",
    "writer.format.center",
    "writer.format.align_right",
    "writer.format.justify",
    "writer.list.bullets",
    "writer.list.numbering",
    "writer.changes.record",
    "writer.changes.show",
];

fn invoke_for(spec: &CommandSpec<Session>) -> Option<Invoke> {
    match spec.id {
        "writer.file.save" => return Some(Invoke::Save),
        "writer.file.save_as" => {
            return Some(Invoke::SaveFile {
                param: "URL",
                pdf: false,
            });
        }
        "writer.file.export_pdf" | "writer.file.export_pdf_direct" => {
            return Some(Invoke::SaveFile {
                param: "URL",
                pdf: true,
            });
        }
        "writer.tools.word_count" => return Some(Invoke::Report),
        _ => {}
    }
    if let Some(f) = crate::forms::form_for(spec.id) {
        return Some(Invoke::Form(f.id));
    }
    // A command that needs parameters and has no form can't run from a menu yet.
    if spec.params.iter().any(|p| p.required) {
        return None;
    }
    Some(Invoke::Run)
}

/// How a command runs from a menu, a button or its shortcut, or `None` when it can't run from
/// there yet.
pub fn invoke_of(id: &str) -> Option<Invoke> {
    writer_registry().get(id).and_then(invoke_for)
}

fn item(uno: &str, reg: &Registry<Session>) -> Option<Item> {
    let id = command_for(uno)?;
    let label_of = |fallback: &str| labels().get(uno).cloned().unwrap_or_else(|| fallback.to_string());
    if let Some(u) = UI_COMMANDS.iter().find(|u| u.id == id) {
        return Some(Item {
            command: u.id,
            uno: uno.to_string(),
            label: label_of(u.label),
            shortcut: u.shortcut,
            invoke: crate::forms::form_for(u.id).map_or(Invoke::Run, |f| Invoke::Form(f.id)),
            toggle: u.toggle,
        });
    }
    let spec = reg.get(id)?;
    let invoke = invoke_for(spec)?;
    Some(Item {
        command: spec.id,
        uno: uno.to_string(),
        label: label_of(spec.label),
        shortcut: spec.shortcut,
        invoke,
        toggle: TOGGLES.contains(&spec.id),
    })
}

/// Drops separators at the ends and in runs.
fn tidy(entries: Vec<Entry>) -> Vec<Entry> {
    let mut out: Vec<Entry> = Vec::new();
    for e in entries {
        if e == Entry::Separator && matches!(out.last(), None | Some(Entry::Separator)) {
            continue;
        }
        out.push(e);
    }
    while out.last() == Some(&Entry::Separator) {
        out.pop();
    }
    out
}

const MENU_NS: &str = "http://openoffice.org/2001/menu";

fn read_menu(node: roxmltree::Node<'_, '_>, reg: &Registry<Session>) -> Option<Menu> {
    let uno = node.attribute((MENU_NS, "id")).unwrap_or_default().to_string();
    let popup = node.children().find(|c| c.has_tag_name((MENU_NS, "menupopup")))?;
    let mut entries = Vec::new();
    for c in popup.children().filter(|c| c.is_element()) {
        match c.tag_name().name() {
            "menuitem" => {
                if let Some(i) = c.attribute((MENU_NS, "id")).and_then(|u| item(u, reg)) {
                    // AOO lists Insert Table twice (Insert and Table menus); both stay.
                    entries.push(Entry::Item(i));
                }
            }
            "menuseparator" => entries.push(Entry::Separator),
            "menu" => {
                if let Some(m) = read_menu(c, reg) {
                    entries.push(Entry::Submenu(m));
                }
            }
            _ => {}
        }
    }
    let entries = tidy(entries);
    if entries.is_empty() {
        return None;
    }
    let label = labels()
        .get(&uno)
        .cloned()
        .unwrap_or_else(|| uno.trim_start_matches(".uno:").to_string());
    Some(Menu { uno, label, entries })
}

/// Writer's menu bar: AOO's menus, with the entries that have a command here.
pub fn writer_menubar() -> Vec<Menu> {
    let reg = writer_registry();
    let doc = parse(MENUBAR).expect("menubar.xml is XML");
    doc.root_element()
        .children()
        .filter(|c| c.has_tag_name((MENU_NS, "menu")))
        .filter_map(|m| read_menu(m, reg))
        .collect()
}

const TOOLBAR_NS: &str = "http://openoffice.org/2001/toolbar";
const XLINK_NS: &str = "http://www.w3.org/1999/xlink";

fn read_toolbar(name: &'static str, src: &str) -> Toolbar {
    let reg = writer_registry();
    let doc = parse(src).expect("toolbar files are XML");
    let mut tools = Vec::new();
    for c in doc.root_element().children().filter(|c| c.is_element()) {
        match c.tag_name().name() {
            "toolbaritem" => {
                if c.attribute((TOOLBAR_NS, "visible")) == Some("false") {
                    continue;
                }
                let Some(uno) = c.attribute((XLINK_NS, "href")) else {
                    continue;
                };
                match uno {
                    ".uno:StyleApply" => tools.push(Tool::StyleBox),
                    ".uno:CharFontName" => tools.push(Tool::FontName),
                    ".uno:FontHeight" => tools.push(Tool::FontSize),
                    _ => {
                        if let Some(i) = item(uno, reg) {
                            tools.push(Tool::Button(i));
                        }
                    }
                }
            }
            "toolbarseparator" => tools.push(Tool::Separator),
            _ => {}
        }
    }
    let mut out: Vec<Tool> = Vec::new();
    for t in tools {
        if t == Tool::Separator && matches!(out.last(), None | Some(Tool::Separator)) {
            continue;
        }
        out.push(t);
    }
    while out.last() == Some(&Tool::Separator) {
        out.pop();
    }
    Toolbar { name, tools: out }
}

/// Writer's Standard and Formatting toolbars, with the buttons AOO shows by default that have a
/// command here.
pub fn writer_toolbars() -> Vec<Toolbar> {
    vec![
        read_toolbar("standardbar", STANDARDBAR),
        read_toolbar("textobjectbar", TEXTOBJECTBAR),
    ]
}

/// The compact formatting bar a phone or tablet shows above its keyboard. AOO has no such
/// configuration, so it is listed here by command, with the items the desktop menus and
/// toolbars already describe.
pub const MOBILE_TOOLS: &[&str] = &[
    "writer.edit.undo",
    "writer.edit.redo",
    "",
    "writer.format.bold",
    "writer.format.italic",
    "writer.format.underline",
    "",
    "writer.list.bullets",
    "writer.list.numbering",
    "",
    "writer.format.align_left",
    "writer.format.center",
    "writer.format.align_right",
];

/// The mobile formatting bar: [`MOBILE_TOOLS`] as toolbar tools, an empty id a separator.
pub fn writer_mobile_toolbar() -> Toolbar {
    let bars = writer_toolbars();
    let menus = writer_menubar();
    let known: Vec<&Item> = bars
        .iter()
        .flat_map(Toolbar::items)
        .chain(menus.iter().flat_map(Menu::items))
        .collect();
    let tools = MOBILE_TOOLS
        .iter()
        .filter_map(|id| {
            if id.is_empty() {
                return Some(Tool::Separator);
            }
            known
                .iter()
                .find(|i| i.command == *id)
                .map(|i| Tool::Button((*i).clone()))
        })
        .collect();
    Toolbar {
        name: "mobilebar",
        tools,
    }
}

/// A neutral icon name for a command, which each front end maps to its platform's icons.
pub fn icon(command: &str) -> Option<&'static str> {
    Some(match command {
        "app.new" => "document-new",
        "app.open" => "document-open",
        "writer.file.save" => "document-save",
        "writer.file.save_as" => "document-save-as",
        "writer.file.export_pdf" | "writer.file.export_pdf_direct" => "export-pdf",
        "writer.edit.cut" => "edit-cut",
        "writer.edit.copy" => "edit-copy",
        "writer.edit.paste" => "edit-paste",
        "writer.edit.undo" => "edit-undo",
        "writer.edit.redo" => "edit-redo",
        "writer.edit.find_replace" => "edit-find-replace",
        "writer.insert.table" => "insert-table",
        "writer.insert.hyperlink" => "insert-link",
        "writer.format.bold" => "format-text-bold",
        "writer.format.italic" => "format-text-italic",
        "writer.format.underline" => "format-text-underline",
        "writer.format.strikeout" => "format-text-strikethrough",
        "writer.format.align_left" => "format-justify-left",
        "writer.format.center" => "format-justify-center",
        "writer.format.align_right" => "format-justify-right",
        "writer.format.justify" => "format-justify-fill",
        "writer.format.indent_less" => "format-indent-less",
        "writer.format.indent_more" => "format-indent-more",
        "writer.list.bullets" => "list-bullets",
        "writer.list.numbering" => "list-numbering",
        "writer.format.font_color" => "font-color",
        "writer.format.highlight" => "highlight",
        "view.zoom_in" => "zoom-in",
        "view.zoom_out" => "zoom-out",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mobile_bar_has_every_listed_command_in_order() {
        let bar = writer_mobile_toolbar();
        assert_eq!(bar.tools.len(), MOBILE_TOOLS.len());
        for (t, id) in bar.tools.iter().zip(MOBILE_TOOLS) {
            match t {
                Tool::Separator => assert!(id.is_empty()),
                Tool::Button(i) => assert_eq!(i.command, *id),
                other => panic!("unexpected {other:?}"),
            }
        }
        let bold = bar
            .items()
            .into_iter()
            .find(|i| i.command == "writer.format.bold")
            .unwrap();
        assert!(bold.toggle);
    }

    fn find<'a>(menus: &'a [Menu], label: &str) -> &'a Menu {
        menus
            .iter()
            .find(|m| m.label.replace('~', "") == label)
            .unwrap_or_else(|| panic!("no {label} menu"))
    }

    #[test]
    fn menubar_follows_aoo_order_and_labels() {
        let menus = writer_menubar();
        let names: Vec<String> = menus.iter().map(|m| m.label.replace('~', "")).collect();
        assert_eq!(
            names,
            [
                "File", "Edit", "View", "Insert", "Format", "Table", "Tools", "Help"
            ],
            "AOO's top menus, in AOO's order"
        );
        let file = find(&menus, "File");
        let cmds: Vec<&str> = file.items().iter().map(|i| i.command).collect();
        assert_eq!(cmds[..2], ["app.new", "app.open"]);
        assert!(cmds.contains(&"writer.file.save"));
        assert!(cmds.contains(&"writer.file.export_pdf"));
        // Labels come from AOO's command configuration, with their mnemonics.
        let save_as = file
            .items()
            .into_iter()
            .find(|i| i.command == "writer.file.save_as")
            .unwrap();
        assert_eq!(save_as.label, "Save ~As...");
        assert_eq!(save_as.underscore_label(), "Save _As...");
        assert_eq!(
            save_as.invoke,
            Invoke::SaveFile {
                param: "URL",
                pdf: false
            }
        );
    }

    #[test]
    fn every_entry_runs_a_known_command() {
        for m in writer_menubar() {
            for i in m.items() {
                assert!(is_known(i.command), "{} in {}", i.command, m.label);
            }
        }
        for t in writer_toolbars() {
            for i in t.items() {
                assert!(is_known(i.command), "{} in {}", i.command, t.name);
            }
        }
    }

    #[test]
    fn menus_have_no_stray_separators() {
        fn check(m: &Menu) {
            assert!(!m.entries.is_empty(), "{} is empty", m.label);
            assert_ne!(m.entries.first(), Some(&Entry::Separator), "{}", m.label);
            assert_ne!(m.entries.last(), Some(&Entry::Separator), "{}", m.label);
            for w in m.entries.windows(2) {
                assert!(
                    !(w[0] == Entry::Separator && w[1] == Entry::Separator),
                    "{}",
                    m.label
                );
            }
            for e in &m.entries {
                if let Entry::Submenu(s) = e {
                    check(s);
                }
            }
        }
        writer_menubar().iter().for_each(check);
    }

    #[test]
    fn commands_needing_input_ask_for_it() {
        let menus = writer_menubar();
        let all: Vec<Item> = menus
            .iter()
            .flat_map(|m| m.items().into_iter().cloned())
            .collect();
        let by = |id: &str| {
            all.iter()
                .find(|i| i.command == id)
                .unwrap_or_else(|| panic!("{id}"))
        };
        assert_eq!(by("writer.insert.table").invoke, Invoke::Form("insert_table"));
        assert_eq!(by("writer.format.character").invoke, Invoke::Form("character"));
        assert_eq!(by("writer.format.paragraph").invoke, Invoke::Form("paragraph"));
        assert_eq!(by("writer.insert.hyperlink").invoke, Invoke::Form("hyperlink"));
        assert_eq!(by("writer.tools.word_count").invoke, Invoke::Report);
        assert_eq!(by("writer.file.save").invoke, Invoke::Save);
        assert!(by("writer.changes.record").toggle);
    }

    #[test]
    fn formatting_toolbar_has_boxes_and_toggles() {
        let bars = writer_toolbars();
        let fmt = bars.iter().find(|b| b.name == "textobjectbar").unwrap();
        assert!(fmt.tools.contains(&Tool::FontName));
        assert!(fmt.tools.contains(&Tool::FontSize));
        let ids: Vec<&str> = fmt.items().iter().map(|i| i.command).collect();
        for id in [
            "writer.format.bold",
            "writer.format.italic",
            "writer.format.underline",
            "writer.format.align_left",
            "writer.format.center",
            "writer.format.align_right",
            "writer.format.justify",
            "writer.list.numbering",
            "writer.list.bullets",
        ] {
            assert!(ids.contains(&id), "{id}");
        }
        assert!(
            fmt.items()
                .iter()
                .all(|i| !i.toggle || TOGGLES.contains(&i.command))
        );
        let std = bars.iter().find(|b| b.name == "standardbar").unwrap();
        let ids: Vec<&str> = std.items().iter().map(|i| i.command).collect();
        assert_eq!(
            ids[..3],
            ["app.new", "app.open", "writer.file.save"],
            "Standard toolbar starts New, Open, Save"
        );
        assert!(ids.contains(&"writer.edit.undo"));
    }
}
