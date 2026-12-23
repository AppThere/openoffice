//! The display list every renderer and exporter consumes.
//!
//! Layout produces pages of simple drawing items in points (1/72 inch), with y growing down from
//! the top of the page. `rso-render` turns them into pixels and `rso-pdf` into PDF, so both show
//! exactly the same thing.
//!
//! Ported in spirit from `main/drawinglayer/source/primitive2d`: a flat list of primitives rather
//! than a tree, which is all text layout needs so far.

use std::sync::Arc;

pub use rso_fonts::{Face, FontData};

/// An sRGB colour with alpha.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const BLACK: Color = Color::rgb(0, 0, 0);
    pub const WHITE: Color = Color::rgb(255, 255, 255);

    pub const fn rgb(r: u8, g: u8, b: u8) -> Color {
        Color { r, g, b, a: 255 }
    }

    /// From AOO's `0xRRGGBB` integer.
    pub const fn from_u32(c: u32) -> Color {
        Color::rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
    }
}

/// A rectangle in points.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// One glyph of a run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glyph {
    pub id: u32,
    /// Position of the glyph's origin from the run's origin, in points.
    pub x: f64,
    pub y: f64,
    /// How far the next glyph would go without explicit placement, in points.
    pub advance: f64,
    /// The bytes of the run's text this glyph stands for.
    pub text: (u32, u32),
}

/// Glyphs of one face at one size and colour, on one baseline.
#[derive(Clone, Debug)]
pub struct GlyphRun {
    pub face: Arc<Face>,
    /// Font size in points.
    pub size: f64,
    pub color: Color,
    /// Start of the baseline, in points from the page's top left.
    pub x: f64,
    pub y: f64,
    pub glyphs: Vec<Glyph>,
    /// The text the glyphs show, so exported PDFs can be searched and copied from.
    pub text: String,
}

/// An image as its file (PNG, JPEG, GIF, BMP…); renderers decode it.
#[derive(Clone, Debug)]
pub struct Image {
    pub data: Arc<Vec<u8>>,
}

/// One thing to draw.
#[derive(Clone, Debug)]
pub enum Item {
    Glyphs(GlyphRun),
    /// A filled rectangle.
    Fill {
        rect: Rect,
        color: Color,
    },
    /// A straight line of a given width.
    Line {
        x0: f64,
        y0: f64,
        x1: f64,
        y1: f64,
        width: f64,
        color: Color,
    },
    Image {
        rect: Rect,
        image: Image,
    },
    /// Items drawn only inside `rect`.
    Clip {
        rect: Rect,
        items: Vec<Item>,
    },
    /// Draws nothing: where a line of text sits, so a view can put the caret, draw a selection
    /// and find what a click hits.
    TextLine(TextLine),
}

/// Where one laid-out line of a paragraph sits on its page.
///
/// Offsets are characters of the source paragraph as the document model counts them (Writer's
/// counting: a field or a frame is one character), not bytes of the shown text.
#[derive(Clone, Debug, PartialEq)]
pub struct TextLine {
    /// Which paragraph the line belongs to: the address of the source paragraph in the document
    /// the layout was made from. It only means something next to that document, unchanged.
    pub para: usize,
    /// The first offset on the line and the offset after its last character.
    pub start: usize,
    pub end: usize,
    /// The caret's x, in points from the page's left, for each offset `start..=end`.
    pub carets: Vec<f64>,
    /// The line's top and height, and its baseline, in points from the page's top.
    pub top: f64,
    pub height: f64,
    pub baseline: f64,
}

impl TextLine {
    /// The caret's x at `offset`, clamped to the line.
    pub fn caret_x(&self, offset: usize) -> f64 {
        let i = offset.clamp(self.start, self.end) - self.start;
        self.carets.get(i).or(self.carets.last()).copied().unwrap_or(0.0)
    }

    /// The offset whose caret is nearest to `x`.
    pub fn offset_at(&self, x: f64) -> usize {
        let mut best = (self.start, f64::INFINITY);
        for (i, cx) in self.carets.iter().enumerate() {
            let d = (cx - x).abs();
            if d < best.1 {
                best = (self.start + i, d);
            }
        }
        best.0
    }
}

/// A page and what is drawn on it.
#[derive(Clone, Debug, Default)]
pub struct Page {
    /// In points.
    pub width: f64,
    pub height: f64,
    pub items: Vec<Item>,
}

impl Page {
    /// The text lines on the page, in drawing order, including those inside clips.
    pub fn text_lines(&self) -> Vec<&TextLine> {
        fn walk<'a>(items: &'a [Item], out: &mut Vec<&'a TextLine>) {
            for i in items {
                match i {
                    Item::TextLine(l) => out.push(l),
                    Item::Clip { items, .. } => walk(items, out),
                    _ => {}
                }
            }
        }
        let mut out = Vec::new();
        walk(&self.items, &mut out);
        out
    }
}

/// A laid-out document.
#[derive(Clone, Debug, Default)]
pub struct Document {
    pub pages: Vec<Page>,
    pub title: Option<String>,
}
