//! PDF export of the display list, with krilla.
//!
//! Text is written as real text: each glyph run embeds its (subset) font and carries the text it
//! shows, so the PDF can be searched and copied from, as AOO's export can. Ported in spirit from
//! `main/vcl/source/gdi/pdfwriter_impl.cxx`, which writes VCL's drawing calls the same way.

use std::collections::HashMap;

use krilla::color::rgb;
use krilla::geom::{PathBuilder, Point, Rect as KRect, Size, Transform};
use krilla::image::Image;
use krilla::metadata::Metadata;
use krilla::page::PageSettings;
use krilla::paint::{Fill, FillRule, Stroke};
use krilla::surface::Surface;
use krilla::text::{Font, GlyphId, KrillaGlyph};
use rso_scene::{Color, Document, GlyphRun, Item, Rect};

/// What went wrong writing a PDF.
#[derive(Debug)]
pub struct Error(String);

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "PDF export failed: {}", self.0)
    }
}

impl std::error::Error for Error {}

/// Writes a laid-out document as PDF.
pub fn export(doc: &Document) -> Result<Vec<u8>, Error> {
    let mut pdf = krilla::Document::new();
    if let Some(title) = &doc.title {
        pdf.set_metadata(Metadata::new().title(title.clone()));
    }
    let mut cx = Cx::default();
    for page in &doc.pages {
        let settings = PageSettings::from_wh(page.width.max(1.0) as f32, page.height.max(1.0) as f32)
            .ok_or_else(|| Error("page size".into()))?;
        let mut p = pdf.start_page_with(settings);
        let mut surface = p.surface();
        cx.items(&mut surface, &page.items);
        surface.finish();
        p.finish();
    }
    pdf.finish().map_err(|e| Error(format!("{e:?}")))
}

#[derive(Default)]
struct Cx {
    fonts: HashMap<u32, Option<Font>>,
    images: HashMap<usize, Option<Image>>,
}

impl Cx {
    fn items(&mut self, s: &mut Surface, items: &[Item]) {
        for item in items {
            match item {
                Item::Glyphs(run) => self.run(s, run),
                Item::Fill { rect, color } => {
                    if let Some(path) = rect_path(rect) {
                        s.set_stroke(None);
                        s.set_fill(Some(fill(*color)));
                        s.draw_path(&path);
                    }
                }
                Item::Line {
                    x0,
                    y0,
                    x1,
                    y1,
                    width,
                    color,
                } => {
                    let mut pb = PathBuilder::new();
                    pb.move_to(*x0 as f32, *y0 as f32);
                    pb.line_to(*x1 as f32, *y1 as f32);
                    if let Some(path) = pb.finish() {
                        s.set_fill(None);
                        s.set_stroke(Some(Stroke {
                            paint: rgb::Color::new(color.r, color.g, color.b).into(),
                            // A zero width is a hairline; PDF viewers draw it one pixel wide.
                            width: *width as f32,
                            opacity: opacity(*color),
                            ..Stroke::default()
                        }));
                        s.draw_path(&path);
                        s.set_stroke(None);
                    }
                }
                Item::Image { rect, image } => {
                    let key = std::sync::Arc::as_ptr(&image.data) as usize;
                    let img = self
                        .images
                        .entry(key)
                        .or_insert_with(|| decode(image.data.clone()))
                        .clone();
                    if let (Some(img), Some(size)) = (img, Size::from_wh(rect.w as f32, rect.h as f32)) {
                        s.push_transform(&Transform::from_translate(rect.x as f32, rect.y as f32));
                        s.draw_image(img, size);
                        s.pop();
                    }
                }
                Item::Clip { rect, items } => {
                    if let Some(path) = rect_path(rect) {
                        s.push_clip_path(&path, &FillRule::NonZero);
                        self.items(s, items);
                        s.pop();
                    }
                }
                Item::TextLine(_) => {}
            }
        }
    }

    fn run(&mut self, s: &mut Surface, run: &GlyphRun) {
        let data = &run.face.data;
        let Some(font) = self
            .fonts
            .entry(data.id)
            .or_insert_with(|| Font::new(data.bytes.clone().into(), data.index))
            .clone()
        else {
            return;
        };
        if run.glyphs.is_empty() || run.size <= 0.0 {
            return;
        }
        let size = run.size;
        let first_x = run.glyphs[0].x;
        let glyphs: Vec<KrillaGlyph> = run
            .glyphs
            .iter()
            .enumerate()
            .map(|(i, g)| {
                // krilla places glyphs by advances; ours are absolute, so the advance is the
                // distance to the next glyph and nothing is lost to rounding.
                let adv = match run.glyphs.get(i + 1) {
                    Some(n) => n.x - g.x,
                    None => g.advance,
                };
                let (a, b) = g.text;
                let (a, b) = (a as usize, b as usize);
                let range = if a <= b && b <= run.text.len() { a..b } else { 0..0 };
                KrillaGlyph::new(
                    GlyphId::new(g.id),
                    (adv / size) as f32,
                    0.0,
                    (-g.y / size) as f32,
                    0.0,
                    range,
                    None,
                )
            })
            .collect();
        s.set_stroke(None);
        s.set_fill(Some(fill(run.color)));
        s.draw_glyphs(
            Point::from_xy((run.x + first_x) as f32, run.y as f32),
            &glyphs,
            font,
            &run.text,
            size as f32,
            false,
        );
    }
}

fn decode(data: std::sync::Arc<Vec<u8>>) -> Option<Image> {
    let d: krilla::Data = data.clone().into();
    let b = data.as_slice();
    let direct = if b.starts_with(b"\x89PNG") {
        Image::from_png(d, true).ok()
    } else if b.starts_with(&[0xFF, 0xD8]) {
        Image::from_jpeg(d, true).ok()
    } else if b.starts_with(b"GIF8") {
        Image::from_gif(d, true).ok()
    } else {
        None
    };
    direct.or_else(|| {
        let img = image::load_from_memory(b).ok()?.to_rgba8();
        let (w, h) = img.dimensions();
        Some(Image::from_rgba8(img.into_raw(), w, h))
    })
}

fn rect_path(r: &Rect) -> Option<krilla::geom::Path> {
    let mut pb = PathBuilder::new();
    pb.push_rect(KRect::from_xywh(r.x as f32, r.y as f32, r.w as f32, r.h as f32)?);
    pb.finish()
}

fn opacity(c: Color) -> krilla::num::NormalizedF32 {
    krilla::num::NormalizedF32::new(c.a as f32 / 255.0).unwrap_or(krilla::num::NormalizedF32::ONE)
}

fn fill(c: Color) -> Fill {
    Fill {
        paint: rgb::Color::new(c.r, c.g, c.b).into(),
        opacity: opacity(c),
        rule: FillRule::NonZero,
    }
}
