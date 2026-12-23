//! A form from `rso-ui-model` shown as a GTK dialog.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, glib};
use rso_ui_model::forms::{Form, Kind};
use serde_json::{Value, json};

/// One field's control.
enum Control {
    Entry(gtk::Entry),
    Spin(gtk::SpinButton, Kind),
    Check(gtk::CheckButton),
    Choice(gtk::DropDown, &'static [(i64, &'static str)]),
    Color(gtk::ColorDialogButton),
}

impl Control {
    fn value(&self) -> Value {
        match self {
            Control::Entry(e) => json!(e.text().as_str()),
            Control::Spin(s, k) => k.from_display(s.value()),
            Control::Check(c) => json!(c.is_active()),
            Control::Choice(d, items) => items
                .get(d.selected() as usize)
                .map_or(Value::Null, |(v, _)| json!(v)),
            Control::Color(b) => {
                let c = b.rgba();
                let ch = |f: f32| (f.clamp(0.0, 1.0) * 255.0).round() as i64;
                json!((ch(c.red()) << 16) | (ch(c.green()) << 8) | ch(c.blue()))
            }
        }
    }

    fn set(&self, v: &Value) {
        match self {
            Control::Entry(e) => e.set_text(v.as_str().unwrap_or_default()),
            Control::Spin(s, k) => s.set_value(k.to_display(v)),
            Control::Check(c) => c.set_active(v.as_bool().unwrap_or(false)),
            Control::Choice(d, items) => {
                let n = v.as_f64().unwrap_or(0.0) as i64;
                if let Some(i) = items.iter().position(|(x, _)| *x == n) {
                    d.set_selected(i as u32);
                }
            }
            Control::Color(b) => {
                let n = v.as_i64().unwrap_or(0).max(0);
                let ch = |s: i64| ((n >> s) & 0xFF) as f32 / 255.0;
                b.set_rgba(&gdk::RGBA::new(ch(16), ch(8), ch(0), 1.0));
            }
        }
    }

    fn widget(&self) -> gtk::Widget {
        match self {
            Control::Entry(w) => w.clone().upcast(),
            Control::Spin(w, _) => w.clone().upcast(),
            Control::Check(w) => w.clone().upcast(),
            Control::Choice(w, _) => w.clone().upcast(),
            Control::Color(w) => w.clone().upcast(),
        }
    }
}

fn control(kind: Kind) -> Control {
    match kind {
        Kind::Text => Control::Entry(gtk::Entry::new()),
        Kind::Integer { min, max } => {
            Control::Spin(gtk::SpinButton::with_range(min as f64, max as f64, 1.0), kind)
        }
        Kind::Points { min, max } => {
            let s = gtk::SpinButton::with_range(min, max, 0.5);
            s.set_digits(1);
            Control::Spin(s, kind)
        }
        Kind::Length { min_cm, max_cm } => {
            let s = gtk::SpinButton::with_range(min_cm, max_cm, 0.1);
            s.set_digits(2);
            Control::Spin(s, kind)
        }
        Kind::Bool => Control::Check(gtk::CheckButton::new()),
        Kind::Choice(items) => {
            let labels: Vec<&str> = items.iter().map(|(_, l)| *l).collect();
            Control::Choice(gtk::DropDown::from_strings(&labels), items)
        }
        Kind::Color => Control::Color(gtk::ColorDialogButton::new(Some(gtk::ColorDialog::new()))),
    }
}

/// What OK hands the command's parameters to.
type OnAccept = Rc<RefCell<Option<Box<dyn FnOnce(Value)>>>>;

/// An open form.
#[derive(Clone)]
pub struct FormDialog {
    pub window: adw::Window,
    pub form: &'static Form,
    controls: Rc<Vec<Control>>,
    on_accept: OnAccept,
    error: gtk::Label,
}

impl FormDialog {
    /// Builds the dialog with its starting values; `on_accept` gets the command's parameters.
    pub fn new(
        parent: &impl IsA<gtk::Window>,
        form: &'static Form,
        values: &[Value],
        on_accept: impl FnOnce(Value) + 'static,
    ) -> Self {
        let window = adw::Window::builder()
            .modal(true)
            .transient_for(parent)
            .title(form.title.replace('~', ""))
            .default_width(380)
            .build();
        let grid = gtk::Grid::builder()
            .row_spacing(8)
            .column_spacing(12)
            .margin_top(12)
            .margin_bottom(12)
            .margin_start(12)
            .margin_end(12)
            .build();
        let mut controls = Vec::new();
        for (i, (f, v)) in form.fields.iter().zip(values).enumerate() {
            let label = gtk::Label::builder()
                .label(format!("{}:", f.label))
                .xalign(1.0)
                .build();
            let c = control(f.kind);
            c.set(v);
            let w = c.widget();
            w.set_hexpand(true);
            label.set_mnemonic_widget(Some(&w));
            w.update_relation(&[gtk::accessible::Relation::LabelledBy(&[label.upcast_ref()])]);
            grid.attach(&label, 0, i as i32, 1, 1);
            grid.attach(&w, 1, i as i32, 1, 1);
            controls.push(c);
        }
        let error = gtk::Label::builder().xalign(0.0).visible(false).build();
        error.add_css_class("error");
        grid.attach(&error, 0, form.fields.len() as i32, 2, 1);
        let header = adw::HeaderBar::builder()
            .show_end_title_buttons(false)
            .show_start_title_buttons(false)
            .build();
        let cancel = gtk::Button::with_mnemonic("_Cancel");
        let ok = gtk::Button::with_mnemonic("_OK");
        ok.add_css_class("suggested-action");
        header.pack_start(&cancel);
        header.pack_end(&ok);
        let tv = adw::ToolbarView::new();
        tv.add_top_bar(&header);
        tv.set_content(Some(&grid));
        window.set_content(Some(&tv));
        window.set_default_widget(Some(&ok));
        let d = FormDialog {
            window,
            form,
            controls: Rc::new(controls),
            on_accept: Rc::new(RefCell::new(Some(Box::new(on_accept)))),
            error,
        };
        let me = d.clone();
        ok.connect_clicked(move |_| me.accept());
        let w = d.window.clone();
        cancel.connect_clicked(move |_| w.close());
        let me = d.clone();
        let esc = gtk::EventControllerKey::new();
        esc.connect_key_pressed(move |_, k, _, _| {
            if k == gdk::Key::Escape {
                me.window.close();
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        d.window.add_controller(esc);
        for c in d.controls.iter() {
            if let Control::Entry(e) = c {
                let me = d.clone();
                e.connect_activate(move |_| me.accept());
            }
        }
        d
    }

    pub fn present(&self) {
        self.window.present();
    }

    /// The values the dialog shows now, one per field.
    pub fn values(&self) -> Vec<Value> {
        self.controls.iter().map(Control::value).collect()
    }

    /// Sets a field by its parameter name, as a test or a script would.
    pub fn set(&self, name: &str, v: &Value) -> bool {
        match self.form.fields.iter().position(|f| f.name == name) {
            Some(i) => {
                self.controls[i].set(v);
                true
            }
            None => false,
        }
    }

    /// What OK does: checks the required fields, then hands the parameters on and closes.
    pub fn accept(&self) {
        let values = self.values();
        let missing = self.form.missing(&values);
        if !missing.is_empty() {
            self.error.set_label(&format!("Fill in {}.", missing.join(", ")));
            self.error.set_visible(true);
            return;
        }
        if let Some(f) = self.on_accept.borrow_mut().take() {
            f(self.form.params(&values));
        }
        self.window.close();
    }
}
