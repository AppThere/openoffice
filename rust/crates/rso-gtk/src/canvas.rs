//! The document canvas: page images drawn by Rust, the caret and selection over them, and every
//! key, click and input-method event passed to the view model.
//!
//! The canvas implements `GtkAccessibleText`, so AT-SPI readers such as Orca read the document's
//! text, caret and selection from the AccessKit description in `rso-a11y`.

use std::cell::{Cell, OnceCell, RefCell};
use std::rc::Rc;

use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{gdk, glib, graphene, pango};
use rso_a11y::{DocText, Flat, Granularity};
use rso_ui_model::view::{DocumentView, Key, Outcome};

use crate::keys;

/// What the canvas tells its window after an event.
pub type Notify = Box<dyn Fn(&Outcome)>;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Canvas {
        pub view: OnceCell<Rc<RefCell<DocumentView>>>,
        pub im: OnceCell<gtk::IMMulticontext>,
        /// Page images: the layout generation and pixel density they were drawn for.
        pub pages: RefCell<(u64, f64, Vec<Option<gdk::Texture>>)>,
        pub notify: RefCell<Option<Notify>>,
        pub flat: RefCell<Flat>,
        pub dragging: Cell<bool>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Canvas {
        const NAME: &'static str = "RsoCanvas";
        type Type = super::Canvas;
        type ParentType = gtk::Widget;
        type Interfaces = (gtk::AccessibleText,);

        fn class_init(klass: &mut Self::Class) {
            klass.set_css_name("rso-canvas");
            klass.set_accessible_role(gtk::AccessibleRole::TextBox);
        }
    }

    impl ObjectImpl for Canvas {
        fn constructed(&self) {
            self.parent_constructed();
            let obj = self.obj();
            obj.set_focusable(true);
            obj.set_can_focus(true);
            obj.set_focus_on_click(true);
            obj.set_overflow(gtk::Overflow::Hidden);
            obj.update_property(&[
                gtk::accessible::Property::MultiLine(true),
                gtk::accessible::Property::Label("Document"),
            ]);
        }
    }

    impl WidgetImpl for Canvas {
        fn measure(&self, orientation: gtk::Orientation, _for_size: i32) -> (i32, i32, i32, i32) {
            let Some(view) = self.view.get() else {
                return (0, 0, -1, -1);
            };
            let (w, h) = view.borrow().content_size();
            let n = if orientation == gtk::Orientation::Horizontal {
                w
            } else {
                h
            } as i32;
            (n, n, -1, -1)
        }

        fn size_allocate(&self, width: i32, height: i32, baseline: i32) {
            self.parent_size_allocate(width, height, baseline);
            let obj = self.obj();
            if let Some(view) = self.view.get() {
                let page = obj.vadjustment().map_or(f64::from(height), |a| a.page_size());
                view.borrow_mut().set_viewport(f64::from(width), page);
            }
        }

        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            self.obj().draw(snapshot);
        }
    }

    impl AccessibleTextImpl for Canvas {
        fn contents(&self, start: u32, end: u32) -> Option<glib::Bytes> {
            let f = self.flat.borrow();
            let end = if end == u32::MAX {
                f.text.len()
            } else {
                end as usize
            };
            Some(glib::Bytes::from_owned(f.slice(start as usize, end).into_bytes()))
        }

        fn contents_at(
            &self,
            offset: u32,
            granularity: gtk::AccessibleTextGranularity,
        ) -> Option<(u32, u32, glib::Bytes)> {
            let f = self.flat.borrow();
            let g = match granularity {
                gtk::AccessibleTextGranularity::Word => Granularity::Word,
                gtk::AccessibleTextGranularity::Sentence => Granularity::Sentence,
                gtk::AccessibleTextGranularity::Line => Granularity::Line,
                gtk::AccessibleTextGranularity::Paragraph => Granularity::Paragraph,
                _ => Granularity::Character,
            };
            let (a, b) = f.range_at(offset as usize, g);
            Some((
                a as u32,
                b as u32,
                glib::Bytes::from_owned(f.slice(a, b).into_bytes()),
            ))
        }

        fn caret_position(&self) -> u32 {
            self.flat.borrow().caret as u32
        }

        fn selection(&self) -> Vec<gtk::AccessibleTextRange> {
            self.flat
                .borrow()
                .selection()
                .map(|(a, b)| gtk::AccessibleTextRange::new(a, b - a))
                .into_iter()
                .collect()
        }

        fn attributes(&self, _offset: u32) -> Vec<(gtk::AccessibleTextRange, glib::GString, glib::GString)> {
            vec![]
        }

        fn default_attributes(&self) -> Vec<(glib::GString, glib::GString)> {
            vec![]
        }
    }
}

glib::wrapper! {
    pub struct Canvas(ObjectSubclass<imp::Canvas>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::AccessibleText, gtk::Buildable, gtk::ConstraintTarget;
}

impl Canvas {
    pub fn new(view: Rc<RefCell<DocumentView>>) -> Self {
        let c: Canvas = glib::Object::new();
        let _ = c.imp().view.set(view);
        c.wire_input();
        c.refresh_accessible();
        c
    }

    pub fn view(&self) -> &Rc<RefCell<DocumentView>> {
        self.imp().view.get().expect("the canvas has a view")
    }

    /// Called after every event that may have changed the document or the selection.
    pub fn set_notify(&self, f: Notify) {
        *self.imp().notify.borrow_mut() = Some(f);
    }

    pub fn im_context(&self) -> &gtk::IMMulticontext {
        self.imp().im.get().expect("the canvas has an input method")
    }

    /// The text a screen reader reads, as last given to it.
    pub fn accessible_text(&self) -> Flat {
        self.imp().flat.borrow().clone()
    }

    fn scrolled(&self) -> Option<gtk::Viewport> {
        self.parent().and_downcast::<gtk::Viewport>()
    }

    fn vadjustment(&self) -> Option<gtk::Adjustment> {
        self.scrolled().and_then(|v| v.vadjustment())
    }

    fn hadjustment(&self) -> Option<gtk::Adjustment> {
        self.scrolled().and_then(|v| v.hadjustment())
    }

    fn wire_input(&self) {
        let im = gtk::IMMulticontext::new();
        im.set_client_widget(Some(self));
        im.set_use_preedit(true);
        let _ = self.imp().im.set(im.clone());

        let me = self.downgrade();
        im.connect_commit(move |_, text| {
            if let Some(c) = me.upgrade() {
                let o = c.view().borrow_mut().commit(text);
                c.after(&o);
            }
        });
        let me = self.downgrade();
        im.connect_preedit_changed(move |im| {
            if let Some(c) = me.upgrade() {
                let (text, _, cursor) = im.preedit_string();
                c.view().borrow_mut().set_preedit(&text, cursor.max(0) as usize);
                c.queue_draw();
            }
        });
        let me = self.downgrade();
        im.connect_preedit_end(move |_| {
            if let Some(c) = me.upgrade() {
                c.view().borrow_mut().set_preedit("", 0);
                c.queue_draw();
            }
        });
        let me = self.downgrade();
        im.connect_retrieve_surrounding(move |im| {
            let Some(c) = me.upgrade() else { return false };
            let Some(s) = c.view().borrow().surrounding() else {
                return false;
            };
            im.set_surrounding_with_selection(&s.text, s.cursor as i32, s.anchor as i32);
            true
        });
        let me = self.downgrade();
        im.connect_delete_surrounding(move |_, offset, n| {
            let Some(c) = me.upgrade() else { return false };
            let o = c
                .view()
                .borrow_mut()
                .delete_surrounding(offset as isize, n.max(0) as usize);
            c.after(&o);
            o != Outcome::Ignored
        });

        let keys = gtk::EventControllerKey::new();
        keys.set_im_context(Some(&im));
        let me = self.downgrade();
        keys.connect_key_pressed(move |_, keyval, keycode, state| {
            let Some(c) = me.upgrade() else {
                return glib::Propagation::Proceed;
            };
            if c.press_key(keyval, keycode, state) {
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        });
        self.add_controller(keys);

        let focus = gtk::EventControllerFocus::new();
        let me = self.downgrade();
        focus.connect_enter(move |_| {
            if let Some(c) = me.upgrade() {
                c.im_context().focus_in();
                c.queue_draw();
            }
        });
        let me = self.downgrade();
        focus.connect_leave(move |_| {
            if let Some(c) = me.upgrade() {
                c.im_context().focus_out();
                c.queue_draw();
            }
        });
        self.add_controller(focus);

        let click = gtk::GestureClick::new();
        click.set_button(gdk::BUTTON_PRIMARY);
        let me = self.downgrade();
        click.connect_pressed(move |g, n, x, y| {
            let Some(c) = me.upgrade() else { return };
            c.grab_focus();
            c.im_context().reset();
            let shift = g.current_event_state().contains(gdk::ModifierType::SHIFT_MASK);
            c.imp().dragging.set(true);
            let o = c.view().borrow_mut().click(x, y, n.max(1) as u32, shift);
            c.after(&o);
        });
        let me = self.downgrade();
        click.connect_released(move |_, _, _, _| {
            if let Some(c) = me.upgrade() {
                c.imp().dragging.set(false);
            }
        });
        let me = self.downgrade();
        click.connect_stopped(move |_| {
            if let Some(c) = me.upgrade() {
                c.imp().dragging.set(false);
            }
        });
        self.add_controller(click);

        let drag = gtk::GestureDrag::new();
        drag.set_button(gdk::BUTTON_PRIMARY);
        let me = self.downgrade();
        drag.connect_drag_update(move |g, dx, dy| {
            let Some(c) = me.upgrade() else { return };
            if let Some((x, y)) = g.start_point() {
                let o = c.view().borrow_mut().drag(x + dx, y + dy);
                c.after(&o);
            }
        });
        self.add_controller(drag);
    }

    /// A key the input method passed on. Returns whether the canvas used it.
    pub fn press_key(&self, keyval: gdk::Key, _keycode: u32, state: gdk::ModifierType) -> bool {
        let Some(key) = keys::key_from(keyval, state) else {
            return false;
        };
        self.press(&key)
    }

    /// A key in the view model's terms.
    pub fn press(&self, key: &Key) -> bool {
        let o = self.view().borrow_mut().key(key);
        self.after(&o);
        o != Outcome::Ignored
    }

    /// Updates everything that follows from a change: size, drawing, the input method's idea
    /// of where the caret is, the accessible text, and the window.
    pub fn after(&self, o: &Outcome) {
        if *o == Outcome::Ignored {
            return;
        }
        self.queue_resize();
        self.queue_draw();
        self.scroll_to_caret();
        if let Some(r) = self.view().borrow().caret_rect() {
            let area = gdk::Rectangle::new(r.x as i32, r.y as i32, r.width.max(1.0) as i32, r.height as i32);
            self.im_context().set_cursor_location(&area);
        }
        self.refresh_accessible();
        if let Some(n) = self.imp().notify.borrow().as_ref() {
            n(o);
        }
    }

    /// Gives screen readers the text as it is now, and tells them what changed.
    pub fn refresh_accessible(&self) {
        let flat = DocText::new(&self.view().borrow()).flat();
        let old = self.imp().flat.replace(flat.clone());
        if old.text != flat.text {
            let changed_from = old
                .text
                .iter()
                .zip(&flat.text)
                .take_while(|(a, b)| a == b)
                .count() as u32;
            if !old.text.is_empty() {
                self.update_contents(
                    gtk::AccessibleTextContentChange::Remove,
                    changed_from,
                    old.text.len() as u32,
                );
            }
            self.update_contents(
                gtk::AccessibleTextContentChange::Insert,
                changed_from,
                flat.text.len() as u32,
            );
        }
        if old.caret != flat.caret {
            self.update_caret_position();
        }
        if old.selection() != flat.selection() {
            self.update_selection_bound();
        }
    }

    /// Scrolls so the caret shows.
    pub fn scroll_to_caret(&self) {
        let Some(r) = self.view().borrow().caret_rect() else {
            return;
        };
        let margin = 24.0;
        if let Some(v) = self.vadjustment() {
            let (top, page) = (v.value(), v.page_size());
            if r.y - margin < top {
                v.set_value((r.y - margin).max(0.0));
            } else if r.y + r.height + margin > top + page {
                v.set_value(r.y + r.height + margin - page);
            }
        }
        if let Some(h) = self.hadjustment() {
            let (left, page) = (h.value(), h.page_size());
            if r.x - margin < left {
                h.set_value((r.x - margin).max(0.0));
            } else if r.x + margin > left + page {
                h.set_value(r.x + margin - page);
            }
        }
    }

    /// The part of the canvas that shows.
    fn visible(&self) -> rso_ui_model::view::Rect {
        let (w, h) = (f64::from(self.width()), f64::from(self.height()));
        let (x, width) = self
            .hadjustment()
            .map_or((0.0, w), |a| (a.value(), a.page_size()));
        let (y, height) = self
            .vadjustment()
            .map_or((0.0, h), |a| (a.value(), a.page_size()));
        rso_ui_model::view::Rect {
            x,
            y,
            width: if width > 0.0 { width } else { w },
            height: if height > 0.0 { height } else { h },
        }
    }

    fn draw(&self, snapshot: &gtk::Snapshot) {
        let mut view = self.view().borrow_mut();
        let density = f64::from(self.scale_factor()) * view.zoom();
        let visible = self.visible();
        let rects = view.page_rects();
        {
            let mut pages = self.imp().pages.borrow_mut();
            if pages.0 != view.generation() || pages.1 != density || pages.2.len() != rects.len() {
                *pages = (view.generation(), density, vec![None; rects.len()]);
            }
        }
        let shadow = gdk::RGBA::new(0.0, 0.0, 0.0, 0.18);
        for (i, r) in rects.iter().enumerate() {
            let shown = rso_ui_model::view::Rect {
                x: r.x - 4.0,
                y: r.y - 4.0,
                width: r.width + 8.0,
                height: r.height + 8.0,
            };
            if !shown.intersects(&visible) {
                continue;
            }
            snapshot.append_color(
                &shadow,
                &graphene::Rect::new(
                    (r.x + 2.0) as f32,
                    (r.y + 2.0) as f32,
                    r.width as f32,
                    r.height as f32,
                ),
            );
            let cached = self.imp().pages.borrow().2[i].clone();
            let tex = match cached {
                Some(t) => Some(t),
                None => view.render_page(i, f64::from(self.scale_factor())).map(|img| {
                    let bytes = glib::Bytes::from_owned(img.data);
                    let t: gdk::Texture = gdk::MemoryTexture::new(
                        img.width as i32,
                        img.height as i32,
                        gdk::MemoryFormat::R8g8b8a8Premultiplied,
                        &bytes,
                        img.width as usize * 4,
                    )
                    .upcast();
                    self.imp().pages.borrow_mut().2[i] = Some(t.clone());
                    t
                }),
            };
            if let Some(t) = tex {
                snapshot.append_texture(
                    &t,
                    &graphene::Rect::new(r.x as f32, r.y as f32, r.width as f32, r.height as f32),
                );
            }
        }
        let accent = self.color();
        let sel = gdk::RGBA::new(0.21, 0.52, 0.89, 0.32);
        for r in view.selection_rects() {
            snapshot.append_color(
                &sel,
                &graphene::Rect::new(r.x as f32, r.y as f32, r.width as f32, r.height as f32),
            );
        }
        let Some(caret) = view.caret_rect() else { return };
        if let Some((text, cursor)) = view.preedit() {
            // Composing text shows over the caret, underlined, until the input method commits.
            let layout = self.create_pango_layout(Some(text));
            let attrs = pango::AttrList::new();
            attrs.insert(pango::AttrInt::new_underline(pango::Underline::Single));
            layout.set_attributes(Some(&attrs));
            let (_, logical) = layout.pixel_extents();
            let x = caret.x as f32;
            let y = (caret.y + (caret.height - f64::from(logical.height())) / 2.0) as f32;
            snapshot.append_color(
                &gdk::RGBA::WHITE,
                &graphene::Rect::new(x, y, logical.width() as f32, logical.height() as f32),
            );
            snapshot.save();
            snapshot.translate(&graphene::Point::new(x, y));
            snapshot.append_layout(&layout, &gdk::RGBA::BLACK);
            snapshot.restore();
            let byte = text.char_indices().nth(cursor).map_or(text.len(), |(b, _)| b);
            let (strong, _) = layout.cursor_pos(byte as i32);
            snapshot.append_color(
                &accent,
                &graphene::Rect::new(
                    x + (strong.x() / pango::SCALE) as f32,
                    y,
                    1.0,
                    logical.height() as f32,
                ),
            );
            return;
        }
        if self.has_focus() {
            snapshot.append_color(
                &gdk::RGBA::BLACK,
                &graphene::Rect::new(
                    caret.x as f32,
                    caret.y as f32,
                    caret.width as f32,
                    caret.height as f32,
                ),
            );
        }
    }
}
