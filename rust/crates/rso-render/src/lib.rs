//! Drawing the display list into pixels.
//!
//! Headless drawing uses tiny-skia (decision 9 is still open; tiny-skia is the plan's
//! recommendation for headless raster, and vello on wgpu for the screen comes with the UI). Glyph
//! outlines come from skrifa, unhinted, as AOO's PDF export draws them.
//!
//! Ported in spirit from `main/drawinglayer/source/processor2d`: each display-list item maps to one
//! tiny-skia call.

use std::cell::RefCell;
use std::collections::HashMap;

use rso_scene::{Color, Document, GlyphRun, Item, Page, Rect};
use skrifa::{FontRef, GlyphId, MetadataProvider, instance::Size, outline::DrawSettings};
use tiny_skia::{FillRule, Mask, Paint, PathBuilder, Pixmap, PixmapPaint, Stroke, Transform};

/// Draws pages at a given resolution.
pub struct Renderer {
    dpi: f64,
    background: Option<Color>,
    /// Glyph outlines in font units, by face id and glyph id.
    glyphs: RefCell<HashMap<(u32, u32), Option<tiny_skia::Path>>>,
    images: RefCell<HashMap<usize, Option<Pixmap>>>,
}

impl Renderer {
    /// A renderer at `dpi` dots per inch, on a white page.
    pub fn new(dpi: f64) -> Renderer {
        Renderer {
            dpi,
            background: Some(Color::WHITE),
            glyphs: RefCell::default(),
            images: RefCell::default(),
        }
    }

    /// Leaves the page transparent instead of white.
    pub fn transparent(mut self) -> Renderer {
        self.background = None;
        self
    }

    /// The pixel size of a page.
    pub fn size(&self, page: &Page) -> (u32, u32) {
        let s = self.dpi / 72.0;
        (
            ((page.width * s).round() as u32).max(1),
            ((page.height * s).round() as u32).max(1),
        )
    }

    /// Draws one page.
    pub fn render(&self, page: &Page) -> Pixmap {
        let (w, h) = self.size(page);
        let mut pixmap = Pixmap::new(w, h).expect("page size is not zero");
        if let Some(bg) = self.background {
            pixmap.fill(color(bg));
        }
        let base = Transform::from_scale((self.dpi / 72.0) as f32, (self.dpi / 72.0) as f32);
        self.draw_items(&mut pixmap, &page.items, base, None);
        pixmap
    }

    /// Draws one page and encodes it as PNG.
    pub fn render_png(&self, page: &Page) -> Vec<u8> {
        self.render(page).encode_png().expect("encoding a PNG in memory")
    }

    /// Every page of a document as PNG files.
    pub fn render_document(&self, doc: &Document) -> Vec<Vec<u8>> {
        doc.pages.iter().map(|p| self.render_png(p)).collect()
    }

    fn draw_items(&self, pixmap: &mut Pixmap, items: &[Item], ts: Transform, mask: Option<&Mask>) {
        for item in items {
            match item {
                Item::Glyphs(run) => self.draw_run(pixmap, run, ts, mask),
                Item::Fill { rect, color: c } => {
                    if let Some(r) = skia_rect(rect) {
                        pixmap.fill_rect(r, &paint(*c), ts, mask);
                    }
                }
                Item::Line {
                    x0,
                    y0,
                    x1,
                    y1,
                    width,
                    color: c,
                } => {
                    let mut pb = PathBuilder::new();
                    pb.move_to(*x0 as f32, *y0 as f32);
                    pb.line_to(*x1 as f32, *y1 as f32);
                    if let Some(path) = pb.finish() {
                        // A zero width is a hairline: one device pixel, as in VCL.
                        let hair = 72.0 / self.dpi;
                        let stroke = Stroke {
                            width: width.max(hair) as f32,
                            ..Stroke::default()
                        };
                        pixmap.stroke_path(&path, &paint(*c), &stroke, ts, mask);
                    }
                }
                Item::Image { rect, image } => {
                    let key = std::sync::Arc::as_ptr(&image.data) as usize;
                    let mut cache = self.images.borrow_mut();
                    let img = cache.entry(key).or_insert_with(|| decode(&image.data));
                    if let Some(img) = img
                        && rect.w > 0.0
                        && rect.h > 0.0
                    {
                        let t = ts.pre_translate(rect.x as f32, rect.y as f32).pre_scale(
                            (rect.w / img.width() as f64) as f32,
                            (rect.h / img.height() as f64) as f32,
                        );
                        let paint = PixmapPaint {
                            quality: tiny_skia::FilterQuality::Bilinear,
                            ..PixmapPaint::default()
                        };
                        pixmap.draw_pixmap(0, 0, img.as_ref(), &paint, t, mask);
                    }
                }
                Item::Clip { rect, items } => {
                    let Some(r) = skia_rect(rect) else { continue };
                    let path = PathBuilder::from_rect(r);
                    let clip = match mask {
                        Some(m) => {
                            let mut m = m.clone();
                            m.intersect_path(&path, FillRule::Winding, true, ts);
                            m
                        }
                        None => {
                            let mut m =
                                Mask::new(pixmap.width(), pixmap.height()).expect("page size is not zero");
                            m.fill_path(&path, FillRule::Winding, true, ts);
                            m
                        }
                    };
                    self.draw_items(pixmap, items, ts, Some(&clip));
                }
                Item::TextLine(_) => {}
            }
        }
    }

    fn draw_run(&self, pixmap: &mut Pixmap, run: &GlyphRun, ts: Transform, mask: Option<&Mask>) {
        let face = &run.face;
        let upem = face.metrics.units_per_em.max(1) as f64;
        let scale = (run.size / upem) as f32;
        let paint = paint(run.color);
        let mut cache = self.glyphs.borrow_mut();
        for g in &run.glyphs {
            let path = cache
                .entry((face.data.id, g.id))
                .or_insert_with(|| outline(face, g.id));
            if let Some(path) = path {
                let t = ts
                    .pre_translate((run.x + g.x) as f32, (run.y + g.y) as f32)
                    .pre_scale(scale, -scale);
                pixmap.fill_path(path, &paint, FillRule::Winding, t, mask);
            }
        }
    }
}

/// A glyph's outline in font units, y up.
fn outline(face: &rso_scene::Face, glyph: u32) -> Option<tiny_skia::Path> {
    let font = FontRef::from_index(face.data.data(), face.data.index).ok()?;
    let g = font.outline_glyphs().get(GlyphId::new(glyph))?;
    let mut pen = Pen(PathBuilder::new());
    g.draw(
        DrawSettings::unhinted(Size::unscaled(), skrifa::instance::LocationRef::default()),
        &mut pen,
    )
    .ok()?;
    pen.0.finish()
}

struct Pen(PathBuilder);

impl skrifa::outline::OutlinePen for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to(x, y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to(x, y);
    }
    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        self.0.quad_to(cx0, cy0, x, y);
    }
    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        self.0.cubic_to(cx0, cy0, cx1, cy1, x, y);
    }
    fn close(&mut self) {
        self.0.close();
    }
}

fn decode(data: &[u8]) -> Option<Pixmap> {
    let img = image::load_from_memory(data).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    let mut pixmap = Pixmap::new(w, h)?;
    for (dst, src) in pixmap.pixels_mut().iter_mut().zip(img.pixels()) {
        let [r, g, b, a] = src.0;
        *dst = tiny_skia::ColorU8::from_rgba(r, g, b, a).premultiply();
    }
    Some(pixmap)
}

fn skia_rect(r: &Rect) -> Option<tiny_skia::Rect> {
    tiny_skia::Rect::from_xywh(r.x as f32, r.y as f32, r.w as f32, r.h as f32)
}

fn color(c: Color) -> tiny_skia::Color {
    tiny_skia::Color::from_rgba8(c.r, c.g, c.b, c.a)
}

fn paint(c: Color) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(color(c));
    p.anti_alias = true;
    p
}
