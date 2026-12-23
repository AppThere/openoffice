//! A Writer window: the menu bar and toolbars from AOO's configuration, the canvas, and a
//! status bar, with every menu item a window action that runs a command.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};
use rso_engine::session::Session;
use rso_ui_model::forms::form;
use rso_ui_model::menus::{
    Entry, Invoke, Menu, Tool, Toolbar, UI_COMMANDS, icon, invoke_of, is_ui_command, writer_menubar,
    writer_toolbars,
};
use rso_ui_model::state::StateTracker;
use rso_ui_model::view::{DocumentView, Outcome};
use serde_json::{Value, json};

use crate::canvas::Canvas;
use crate::dialogs::FormDialog;
use crate::keys;

/// The action name for a command id: GTK allows letters, digits, `-` and `.`.
pub fn action_name(id: &str) -> String {
    id.replace('_', "-")
}

struct Inner {
    window: adw::ApplicationWindow,
    view: Rc<RefCell<DocumentView>>,
    canvas: Canvas,
    tracker: RefCell<StateTracker>,
    title: adw::WindowTitle,
    page: gtk::Label,
    words: gtk::Label,
    zoom: gtk::Label,
    status_bar: gtk::Box,
    toasts: adw::ToastOverlay,
    style: gtk::Entry,
    font: gtk::Entry,
    size: gtk::SpinButton,
    /// Set while the window itself writes into the toolbar boxes.
    filling: Cell<bool>,
    close_confirmed: Cell<bool>,
    dialog: RefCell<Option<FormDialog>>,
    messages: RefCell<Vec<String>>,
}

/// A document window.
#[derive(Clone)]
pub struct WriterWindow(Rc<Inner>);

fn menu_model(menu: &Menu) -> gio::Menu {
    let model = gio::Menu::new();
    let mut section = gio::Menu::new();
    for e in &menu.entries {
        match e {
            Entry::Separator => {
                model.append_section(None, &section);
                section = gio::Menu::new();
            }
            Entry::Submenu(m) => section.append_submenu(Some(&m.underscore_label()), &menu_model(m)),
            Entry::Item(i) => {
                let item = gio::MenuItem::new(
                    Some(&i.underscore_label()),
                    Some(&format!("win.{}", action_name(i.command))),
                );
                if let Some(a) = i.shortcut.and_then(keys::accel) {
                    item.set_attribute_value("accel", Some(&a.to_variant()));
                }
                section.append_item(&item);
            }
        }
    }
    model.append_section(None, &section);
    model
}

/// Every command a menu or toolbar shows.
fn all_commands(menus: &[Menu], bars: &[Toolbar]) -> Vec<(&'static str, bool)> {
    let mut out: Vec<(&'static str, bool)> = Vec::new();
    for m in menus {
        for i in m.items() {
            out.push((i.command, i.toggle));
        }
    }
    for b in bars {
        for i in b.items() {
            out.push((i.command, i.toggle));
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

impl WriterWindow {
    /// A window for a document; `app` is `None` in tests.
    pub fn new(app: Option<&adw::Application>, session: Session) -> Self {
        let view = Rc::new(RefCell::new(DocumentView::new(session)));
        let canvas = Canvas::new(view.clone());
        let window = adw::ApplicationWindow::builder()
            .default_width(1100)
            .default_height(800)
            .build();
        if let Some(a) = app {
            window.set_application(Some(a));
        }
        let menus = writer_menubar();
        let bars = writer_toolbars();
        let commands = all_commands(&menus, &bars);
        let tracker = StateTracker::new(commands.iter().map(|(c, _)| *c).collect());

        // Header bar, menu bar and toolbars.
        let title = adw::WindowTitle::new("", "");
        let header = adw::HeaderBar::new();
        header.set_title_widget(Some(&title));
        let menubar_model = gio::Menu::new();
        for m in &menus {
            menubar_model.append_submenu(Some(&m.underscore_label()), &menu_model(m));
        }
        let menubar = gtk::PopoverMenuBar::from_model(Some(&menubar_model));

        let style = gtk::Entry::builder()
            .width_chars(14)
            .placeholder_text("Style")
            .build();
        style.update_property(&[gtk::accessible::Property::Label("Paragraph Style")]);
        let font = gtk::Entry::builder()
            .width_chars(16)
            .placeholder_text("Font")
            .build();
        font.update_property(&[gtk::accessible::Property::Label("Font Name")]);
        let size = gtk::SpinButton::with_range(2.0, 999.0, 0.5);
        size.set_digits(1);
        size.update_property(&[gtk::accessible::Property::Label("Font Size")]);

        let toolbars = gtk::Box::new(gtk::Orientation::Vertical, 0);
        for b in &bars {
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 2);
            row.add_css_class("toolbar");
            row.update_property(&[gtk::accessible::Property::Label(b.name)]);
            for t in &b.tools {
                let w: gtk::Widget = match t {
                    Tool::Separator => gtk::Separator::new(gtk::Orientation::Vertical).upcast(),
                    Tool::StyleBox => style.clone().upcast(),
                    Tool::FontName => font.clone().upcast(),
                    Tool::FontSize => size.clone().upcast(),
                    Tool::Button(i) => {
                        let b: gtk::Button = if i.toggle {
                            gtk::ToggleButton::new().upcast()
                        } else {
                            gtk::Button::new()
                        };
                        match icon(i.command).and_then(keys::icon_name) {
                            Some(n) => b.set_icon_name(n),
                            None => b.set_label(&i.plain_label()),
                        }
                        let tip = match i.shortcut {
                            Some(s) => format!("{} ({s})", i.plain_label()),
                            None => i.plain_label(),
                        };
                        b.set_tooltip_text(Some(&tip));
                        b.update_property(&[gtk::accessible::Property::Label(&i.plain_label())]);
                        b.set_action_name(Some(&format!("win.{}", action_name(i.command))));
                        b.set_has_frame(false);
                        b.set_focus_on_click(false);
                        b.upcast()
                    }
                };
                row.append(&w);
            }
            toolbars.append(&row);
        }

        // Canvas.
        let scrolled = gtk::ScrolledWindow::builder()
            .hexpand(true)
            .vexpand(true)
            .child(&canvas)
            .build();
        scrolled.add_css_class("rso-desk");

        // Status bar.
        let page = gtk::Label::new(None);
        let words = gtk::Label::new(None);
        let zoom = gtk::Label::new(None);
        let status_bar = gtk::Box::new(gtk::Orientation::Horizontal, 18);
        status_bar.set_margin_start(12);
        status_bar.set_margin_end(12);
        status_bar.set_margin_top(4);
        status_bar.set_margin_bottom(4);
        status_bar.append(&page);
        words.set_hexpand(true);
        words.set_xalign(0.0);
        status_bar.append(&words);
        status_bar.append(&zoom);
        status_bar.update_property(&[gtk::accessible::Property::Label("Status Bar")]);

        let toasts = adw::ToastOverlay::new();
        toasts.set_child(Some(&scrolled));
        let tv = adw::ToolbarView::new();
        tv.add_top_bar(&header);
        tv.add_top_bar(&menubar);
        tv.add_top_bar(&toolbars);
        tv.set_content(Some(&toasts));
        tv.add_bottom_bar(&status_bar);
        tv.set_top_bar_style(adw::ToolbarStyle::Raised);
        window.set_content(Some(&tv));

        let w = WriterWindow(Rc::new(Inner {
            window,
            view,
            canvas,
            tracker: RefCell::new(tracker),
            title,
            page,
            words,
            zoom,
            status_bar,
            toasts,
            style,
            font,
            size,
            filling: Cell::new(false),
            close_confirmed: Cell::new(false),
            dialog: RefCell::new(None),
            messages: RefCell::new(vec![]),
        }));
        w.add_actions(&commands);
        w.wire();
        w.refresh(&Outcome::Done);
        gtk::prelude::GtkWindowExt::set_focus(&w.0.window, Some(&w.0.canvas));
        w
    }

    pub fn window(&self) -> &adw::ApplicationWindow {
        &self.0.window
    }

    pub fn canvas(&self) -> &Canvas {
        &self.0.canvas
    }

    pub fn view(&self) -> &Rc<RefCell<DocumentView>> {
        &self.0.view
    }

    /// The form dialog shown last, while it is open.
    pub fn dialog(&self) -> Option<FormDialog> {
        self.0.dialog.borrow().clone()
    }

    /// Messages shown to the person, newest last (errors and reports).
    pub fn messages(&self) -> Vec<String> {
        self.0.messages.borrow().clone()
    }

    /// The status bar's texts: page, words, zoom.
    pub fn status(&self) -> (String, String, String) {
        (
            self.0.page.text().into(),
            self.0.words.text().into(),
            self.0.zoom.text().into(),
        )
    }

    fn add_actions(&self, commands: &[(&'static str, bool)]) {
        for &(id, toggle) in commands {
            let action = if toggle {
                gio::SimpleAction::new_stateful(&action_name(id), None, &false.to_variant())
            } else {
                gio::SimpleAction::new(&action_name(id), None)
            };
            let me = Rc::downgrade(&self.0);
            action.connect_activate(move |_, _| {
                if let Some(inner) = me.upgrade() {
                    WriterWindow(inner).invoke(id);
                }
            });
            self.0.window.add_action(&action);
        }
    }

    fn action(&self, id: &str) -> Option<gio::SimpleAction> {
        self.0
            .window
            .lookup_action(&action_name(id))
            .and_downcast::<gio::SimpleAction>()
    }

    fn wire(&self) {
        let me = Rc::downgrade(&self.0);
        self.0.canvas.set_notify(Box::new(move |o| {
            if let Some(inner) = me.upgrade() {
                let w = WriterWindow(inner);
                if let Outcome::Invoke(id) = o {
                    w.invoke(id);
                } else {
                    w.refresh(o);
                }
            }
        }));

        // Shortcuts work wherever the focus is, as in AOO, once the focused control has had them.
        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Bubble);
        let me = Rc::downgrade(&self.0);
        keys.connect_key_pressed(move |_, keyval, _, state| {
            let Some(inner) = me.upgrade() else {
                return glib::Propagation::Proceed;
            };
            let w = WriterWindow(inner);
            if w.0.canvas.has_focus() {
                return glib::Propagation::Proceed;
            }
            let wants =
                state.intersects(gtk::gdk::ModifierType::CONTROL_MASK | gtk::gdk::ModifierType::ALT_MASK);
            if wants && let Some(k) = keys::key_from(keyval, state) {
                let o = w.0.view.borrow_mut().key(&k);
                if o != Outcome::Ignored {
                    w.0.canvas.after(&o);
                    return glib::Propagation::Stop;
                }
            }
            glib::Propagation::Proceed
        });
        self.0.window.add_controller(keys);

        let me = Rc::downgrade(&self.0);
        self.0.style.connect_activate(move |e| {
            if let Some(inner) = me.upgrade() {
                let w = WriterWindow(inner);
                w.run_and_focus("writer.format.style", json!({ "Style": e.text().as_str() }));
            }
        });
        let me = Rc::downgrade(&self.0);
        self.0.font.connect_activate(move |e| {
            if let Some(inner) = me.upgrade() {
                let w = WriterWindow(inner);
                w.run_and_focus(
                    "writer.format.font_name",
                    json!({ "CharFontName.FamilyName": e.text().as_str() }),
                );
            }
        });
        let me = Rc::downgrade(&self.0);
        self.0.size.connect_value_changed(move |s| {
            if let Some(inner) = me.upgrade() {
                let w = WriterWindow(inner);
                if !w.0.filling.get() {
                    w.run_and_focus(
                        "writer.format.font_size",
                        json!({ "FontHeight.Height": s.value() }),
                    );
                }
            }
        });

        let me = Rc::downgrade(&self.0);
        self.0.window.connect_close_request(move |win| {
            let Some(inner) = me.upgrade() else {
                return glib::Propagation::Proceed;
            };
            let w = WriterWindow(inner);
            if w.0.close_confirmed.get() || !w.0.view.borrow().session().is_modified() {
                return glib::Propagation::Proceed;
            }
            w.ask_to_save(win);
            glib::Propagation::Stop
        });
    }

    fn ask_to_save(&self, win: &adw::ApplicationWindow) {
        let name = self
            .0
            .view
            .borrow()
            .title()
            .trim_start_matches("\u{2022} ")
            .to_string();
        let d = adw::AlertDialog::new(
            Some(&format!("Save changes to “{name}”?")),
            Some("Your changes will be lost if you don't save them."),
        );
        d.add_responses(&[
            ("cancel", "_Cancel"),
            ("discard", "_Don't Save"),
            ("save", "_Save"),
        ]);
        d.set_response_appearance("discard", adw::ResponseAppearance::Destructive);
        d.set_response_appearance("save", adw::ResponseAppearance::Suggested);
        d.set_default_response(Some("save"));
        d.set_close_response("cancel");
        let me = self.clone();
        d.connect_response(None, move |_, r| match r {
            "discard" => me.close_now(),
            "save" => {
                let after = me.clone();
                me.save(Some(Box::new(move || after.close_now())));
            }
            _ => {}
        });
        d.present(Some(win));
    }

    /// Closes the window without asking again, once the question has been answered.
    fn close_now(&self) {
        self.0.close_confirmed.set(true);
        let me = self.clone();
        // The question closes itself after it answers; the window closes after that.
        glib::idle_add_local_once(move || {
            if let Some(d) = me.0.window.visible_dialog() {
                d.force_close();
            }
            me.0.window.close();
        });
    }

    fn run_and_focus(&self, id: &str, params: Value) {
        self.run(id, &params);
        self.0.canvas.grab_focus();
    }

    /// Runs a command and shows its effect, or its error as a toast.
    pub fn run(&self, id: &str, params: &Value) -> Option<Value> {
        let r = self.0.view.borrow_mut().run(id, params);
        match r {
            Ok(v) => {
                self.0.canvas.after(&Outcome::Done);
                Some(v)
            }
            Err(e) => {
                self.toast(&e.to_string());
                None
            }
        }
    }

    fn toast(&self, text: &str) {
        self.0.messages.borrow_mut().push(text.to_string());
        self.0.toasts.add_toast(adw::Toast::new(text));
    }

    /// Carries out a command as its menu item or button does.
    pub fn invoke(&self, id: &str) {
        match id {
            "app.new" => {
                if let Some(app) = self.0.window.application().and_downcast::<adw::Application>() {
                    WriterWindow::new(Some(&app), Session::new_text_document())
                        .window()
                        .present();
                }
            }
            "app.open" => self.open_dialog(),
            "app.close" => {
                self.0.window.close();
            }
            "app.quit" => {
                if let Some(app) = self.0.window.application() {
                    for w in app.windows() {
                        w.close();
                    }
                }
            }
            "app.about" => {
                let about = adw::AboutDialog::builder()
                    .application_name("Writer")
                    .developer_name("AppThere")
                    .version(env!("CARGO_PKG_VERSION"))
                    .license_type(gtk::License::Apache20)
                    .comments("A word processor rewritten from Apache OpenOffice Writer.")
                    .build();
                about.present(Some(&self.0.window));
            }
            "view.zoom_in" | "view.zoom_out" => {
                let z = self.0.view.borrow().zoom();
                self.set_zoom(if id == "view.zoom_in" { z * 1.2 } else { z / 1.2 });
            }
            "view.zoom_100" => self.set_zoom(1.0),
            "view.zoom" => {
                let percent = (self.0.view.borrow().zoom() * 100.0).round();
                let me = self.clone();
                self.show_form("zoom", vec![json!(percent)], move |p| {
                    me.set_zoom(p["Zoom"].as_f64().unwrap_or(100.0) / 100.0);
                });
            }
            "view.status_bar" => {
                let shown = !self.0.status_bar.is_visible();
                self.0.status_bar.set_visible(shown);
                self.refresh(&Outcome::Done);
            }
            "view.full_screen" => {
                if self.0.window.is_fullscreen() {
                    self.0.window.unfullscreen();
                } else {
                    self.0.window.fullscreen();
                }
                self.refresh(&Outcome::Done);
            }
            _ => self.invoke_command(id),
        }
    }

    fn invoke_command(&self, id: &str) {
        match invoke_of(id) {
            Some(Invoke::Run) => {
                self.run(id, &json!({}));
            }
            Some(Invoke::Form(f)) => {
                let Some(form) = form(f) else { return };
                let values = form.initial(self.0.view.borrow_mut().session_mut());
                let me = self.clone();
                let command = form.command;
                self.show_form(f, values, move |p| {
                    me.run(command, &p);
                });
            }
            Some(Invoke::Save) => self.save(None),
            Some(Invoke::SaveFile { param, pdf }) => {
                let me = self.clone();
                let id = id.to_string();
                self.save_dialog(pdf, move |path| {
                    me.run(&id, &json!({ param: path.display().to_string() }));
                });
            }
            Some(Invoke::Report) => {
                if let Some(v) = self.run(id, &json!({})) {
                    self.report(id, &v);
                }
            }
            None => {}
        }
    }

    fn report(&self, id: &str, v: &Value) {
        let text = if id == "writer.tools.word_count" {
            let line = |k: &str| {
                let d = &v["document"];
                let s = &v["selection"];
                format!("{k}: {} (selection {})", d[k], s[k])
            };
            format!(
                "Words: {}\nCharacters including spaces: {}\nCharacters excluding spaces: {}",
                line("words").trim_start_matches("words: "),
                line("characters").trim_start_matches("characters: "),
                line("charactersWithoutSpaces").trim_start_matches("charactersWithoutSpaces: "),
            )
        } else {
            v.to_string()
        };
        self.0.messages.borrow_mut().push(text.clone());
        let d = adw::AlertDialog::new(Some("Word Count"), Some(&text));
        d.add_response("close", "_Close");
        d.present(Some(&self.0.window));
    }

    fn show_form(&self, id: &str, values: Vec<Value>, on_accept: impl FnOnce(Value) + 'static) {
        let Some(f) = form(id) else { return };
        let d = FormDialog::new(&self.0.window, f, &values, on_accept);
        let me = Rc::downgrade(&self.0);
        d.window.connect_close_request(move |_| {
            if let Some(inner) = me.upgrade() {
                inner.dialog.borrow_mut().take();
                inner.canvas.grab_focus();
            }
            glib::Propagation::Proceed
        });
        d.present();
        *self.0.dialog.borrow_mut() = Some(d);
    }

    fn set_zoom(&self, z: f64) {
        self.0.view.borrow_mut().set_zoom(z);
        self.0.canvas.after(&Outcome::Done);
    }

    fn save(&self, then: Option<Box<dyn FnOnce()>>) {
        if self.0.view.borrow().session().path().is_some() {
            if self.run("writer.file.save", &json!({})).is_some()
                && let Some(f) = then
            {
                f();
            }
            return;
        }
        let me = self.clone();
        self.save_dialog(false, move |path| {
            if me
                .run(
                    "writer.file.save_as",
                    &json!({ "URL": path.display().to_string() }),
                )
                .is_some()
                && let Some(f) = then
            {
                f();
            }
        });
    }

    fn save_dialog(&self, pdf: bool, then: impl FnOnce(PathBuf) + 'static) {
        let filter = gtk::FileFilter::new();
        if pdf {
            filter.set_name(Some("PDF"));
            filter.add_suffix("pdf");
        } else {
            filter.set_name(Some("Documents"));
            for s in ["odt", "ott", "txt", "html", "md"] {
                filter.add_suffix(s);
            }
        }
        let filters = gio::ListStore::new::<gtk::FileFilter>();
        filters.append(&filter);
        let stem = self.0.view.borrow().session().title().to_string();
        let d = gtk::FileDialog::builder()
            .title(if pdf { "Export as PDF" } else { "Save As" })
            .initial_name(format!("{stem}.{}", if pdf { "pdf" } else { "odt" }))
            .filters(&filters)
            .modal(true)
            .build();
        d.save(Some(&self.0.window), gio::Cancellable::NONE, move |r| {
            if let Ok(f) = r
                && let Some(p) = f.path()
            {
                then(p);
            }
        });
    }

    fn open_dialog(&self) {
        let filter = gtk::FileFilter::new();
        filter.set_name(Some("Documents"));
        for s in ["odt", "ott", "txt", "html", "htm", "md"] {
            filter.add_suffix(s);
        }
        let filters = gio::ListStore::new::<gtk::FileFilter>();
        filters.append(&filter);
        let d = gtk::FileDialog::builder()
            .title("Open")
            .filters(&filters)
            .modal(true)
            .build();
        let me = self.clone();
        d.open(Some(&self.0.window), gio::Cancellable::NONE, move |r| {
            if let Ok(f) = r
                && let Some(p) = f.path()
            {
                me.open_path(&p);
            }
        });
    }

    /// Opens a file in a new window, closing this one if it is an untouched new document.
    pub fn open_path(&self, path: &std::path::Path) -> Option<WriterWindow> {
        match Session::open(path, None) {
            Ok(s) => {
                let app = self.0.window.application().and_downcast::<adw::Application>();
                let w = WriterWindow::new(app.as_ref(), s);
                w.window().present();
                let pristine = {
                    let v = self.0.view.borrow();
                    v.session().path().is_none() && !v.session().is_modified()
                };
                if pristine {
                    self.0.window.close();
                }
                Some(w)
            }
            Err(e) => {
                self.toast(&format!("Couldn't open {}: {e}", path.display()));
                None
            }
        }
    }

    /// Brings every control up to date with the document and the selection.
    pub fn refresh(&self, _o: &Outcome) {
        let changes = {
            let mut v = self.0.view.borrow_mut();
            self.0.tracker.borrow_mut().update(v.session_mut())
        };
        for (id, st) in changes.commands {
            if let Some(a) = self.action(id) {
                a.set_enabled(st.enabled);
                if let Some(c) = st.checked {
                    a.set_state(&c.to_variant());
                }
            }
        }
        for u in UI_COMMANDS.iter().filter(|u| u.toggle) {
            if let Some(a) = self.action(u.id) {
                let on = match u.id {
                    "view.status_bar" => self.0.status_bar.is_visible(),
                    "view.full_screen" => self.0.window.is_fullscreen(),
                    _ => false,
                };
                a.set_state(&on.to_variant());
            }
        }
        if let Some(b) = changes.boxes {
            self.0.filling.set(true);
            if !self.0.style.has_focus() {
                self.0.style.set_text(&b.style);
            }
            if !self.0.font.has_focus() {
                self.0.font.set_text(&b.font);
            }
            self.0.size.set_value(b.size);
            self.0.filling.set(false);
        }
        let (title, subtitle, page, pages, zoom) = {
            let v = self.0.view.borrow();
            let page = v
                .caret_rect()
                .and_then(|c| v.page_rects().iter().position(|r| c.y < r.y + r.height))
                .unwrap_or(0);
            let subtitle = v
                .session()
                .path()
                .and_then(|p| p.parent())
                .map(|p| p.display().to_string())
                .unwrap_or_default();
            (v.title(), subtitle, page + 1, v.layout().pages.len(), v.zoom())
        };
        self.0.window.set_title(Some(&format!("{title} \u{2014} Writer")));
        self.0.title.set_title(&title);
        self.0.title.set_subtitle(&subtitle);
        self.0.page.set_text(&format!("Page {page} of {pages}"));
        let count = self
            .0
            .view
            .borrow_mut()
            .session_mut()
            .run("writer.tools.word_count", &json!({}));
        if let Ok(c) = count {
            self.0.words.set_text(&format!(
                "{} words, {} characters",
                c["document"]["words"], c["document"]["characters"]
            ));
        }
        self.0.zoom.set_text(&format!("{:.0}%", zoom * 100.0));
    }

    /// Whether a command shows as on (for toggles) and can be used, as the window shows it.
    pub fn action_state(&self, id: &str) -> Option<(bool, Option<bool>)> {
        let a = self.action(id)?;
        Some((a.is_enabled(), a.state().and_then(|s| s.get::<bool>())))
    }

    /// Activates a menu item or button's action, as a click on it does.
    pub fn activate(&self, id: &str) -> bool {
        let name = action_name(id);
        if self.0.window.lookup_action(&name).is_none() || is_ui_command(id) && self.action(id).is_none() {
            return false;
        }
        gtk::prelude::WidgetExt::activate_action(&self.0.window, &format!("win.{name}"), None).is_ok()
    }
}
