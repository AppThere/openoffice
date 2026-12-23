//! Shaping a paragraph's text into clusters of positioned glyphs.
//!
//! Writer measures text on a 600 dpi reference device (`REFDEV_MODE06`), so a glyph's advance
//! and a font's ascent and descent are whole device pixels there. We round the same way, which
//! keeps line breaks and line heights where Writer puts them. Documents saved with
//! `PrinterIndependentLayout` set to `disabled` are measured on the printer instead; headless,
//! that is AOO's generic 300 dpi PostScript printer, which keeps font metrics in thousandths of
//! an em (psprint's AFM-style metrics) and has no external leading. Line heights on it are
//! checked against AOO; its advances are a best fit, so long printer-laid documents can still
//! break lines a little differently.

use std::str::FromStr;
use std::sync::Arc;

use harfrust::{Buffer, Feature, ShapeOptions, ShaperFont};
use rso_fonts::{Face, FontDb};

use crate::fmt::{Caps, CharFmt, ScriptKind};

/// The device text is measured on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Device {
    /// Writer's 600 dpi reference device, for printer-independent layout.
    #[default]
    Reference,
    /// The generic 300 dpi printer, for documents that lay out on the printer.
    Printer,
}

impl Device {
    fn dpi(self) -> f64 {
        match self {
            Device::Reference => 600.0,
            Device::Printer => 300.0,
        }
    }

    /// Twips per device pixel.
    fn twips(self) -> f64 {
        1440.0 / self.dpi()
    }

    /// The font's size in device pixels.
    fn px_size(self, pt: f64) -> f64 {
        match self {
            Device::Reference => pt * self.dpi() / 72.0,
            Device::Printer => (pt * self.dpi() / 72.0).round(),
        }
    }

    /// A length in font units as whole device pixels, in twips.
    fn whole(self, units: i32, upem: u16, pt: f64) -> f64 {
        let upem = f64::from(upem.max(1));
        let (units, upem) = match self {
            Device::Reference => (f64::from(units), upem),
            Device::Printer => ((f64::from(units) * 1000.0 / upem).round(), 1000.0),
        };
        (units * self.px_size(pt) / upem).round() * self.twips()
    }
}

/// A face at a size, with its vertical metrics in twips.
#[derive(Clone, Debug)]
pub struct SizedFont {
    pub face: Arc<Face>,
    /// In points.
    pub size: f64,
    pub ascent: f64,
    pub descent: f64,
    /// The font's line gap, which Writer adds below the line (`AddExternalLeading`).
    pub leading: f64,
    pub device: Device,
}

impl SizedFont {
    pub fn new(face: Arc<Face>, size: f64, device: Device) -> SizedFont {
        let m = face.metrics;
        let px = |v: i32| device.whole(v, m.units_per_em, size);
        // Writer keeps lengths in whole twips, so a line's height is its pixel height rounded to
        // twips, not the sum of rounded parts.
        let ascent = px(m.ascent).round();
        let height = (px(m.ascent) + px(m.descent)).round();
        let gap = match device {
            Device::Reference => px(m.line_gap.max(0)),
            Device::Printer => 0.0,
        };
        let full = (px(m.ascent) + px(m.descent) + gap).round();
        SizedFont {
            ascent,
            descent: height - ascent,
            leading: full - height,
            face,
            size,
            device,
        }
    }

    pub fn height(&self) -> f64 {
        self.ascent + self.descent + self.leading
    }

    /// An advance in font units, in twips, rounded to device pixels.
    pub fn advance(&self, units: i32) -> f64 {
        self.device
            .whole(units, self.face.metrics.units_per_em, self.size)
    }

    fn offset(&self, units: i32) -> f64 {
        let d = self.device;
        f64::from(units) * d.px_size(self.size) / f64::from(self.face.metrics.units_per_em.max(1)) * d.twips()
    }
}

/// What a cluster is, for line breaking and drawing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Text,
    Space,
    Tab,
    /// A manual line break.
    Break,
    /// An inline object (an as-char frame) of this size in twips.
    Object {
        width: f64,
        height: f64,
        index: usize,
    },
    /// Hidden text: takes no room.
    Hidden,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PGlyph {
    pub id: u32,
    /// From the cluster's origin, in twips; `y` grows downwards.
    pub x: f64,
    pub y: f64,
    pub advance: f64,
}

/// The smallest piece of text that lines are built from.
#[derive(Clone, Debug)]
pub struct Cluster {
    /// Bytes of the paragraph's text.
    pub start: usize,
    pub end: usize,
    pub glyphs: Vec<PGlyph>,
    pub width: f64,
    /// Index into [`Shaped::fonts`].
    pub font: usize,
    /// Index into the paragraph's character formats.
    pub fmt: usize,
    pub kind: Kind,
    /// Raised (positive) by this many twips.
    pub rise: f64,
}

/// A segment of the paragraph's text with one format.
#[derive(Clone, Debug)]
pub struct Segment {
    pub start: usize,
    pub end: usize,
    pub fmt: usize,
    pub kind: SegKind,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SegKind {
    Text,
    Tab,
    Break,
    Object { width: f64, height: f64, index: usize },
}

/// A shaped paragraph.
#[derive(Clone, Debug, Default)]
pub struct Shaped {
    pub device: Device,
    pub text: String,
    pub clusters: Vec<Cluster>,
    pub fonts: Vec<SizedFont>,
}

impl Shaped {
    fn font_index(&mut self, face: &Arc<Face>, size: f64) -> usize {
        if let Some(i) = self
            .fonts
            .iter()
            .position(|f| Arc::ptr_eq(&f.face, face) && (f.size - size).abs() < 1e-9)
        {
            return i;
        }
        self.fonts.push(SizedFont::new(face.clone(), size, self.device));
        self.fonts.len() - 1
    }
}

/// The font a format gives a script, as a face.
pub fn face_for(db: &FontDb, fmt: &CharFmt, kind: ScriptKind) -> Arc<Face> {
    let s = fmt.spec(kind);
    db.resolve(&s.family, s.generic, s.bold, s.italic)
}

/// The size text of `fmt` is drawn at, after raising or lowering.
pub fn draw_size(fmt: &CharFmt, kind: ScriptKind) -> f64 {
    let s = fmt.spec(kind).size;
    if fmt.escapement != 0.0 {
        s * fmt.esc_size / 100.0
    } else {
        s
    }
}

fn transform(c: char, caps: Caps, word_start: bool) -> (char, bool) {
    let one = |it: &mut dyn Iterator<Item = char>| -> Option<char> {
        let a = it.next()?;
        if it.next().is_some() { None } else { Some(a) }
    };
    match caps {
        Caps::None => (c, false),
        Caps::Upper => (one(&mut c.to_uppercase()).unwrap_or(c), false),
        Caps::Lower => (one(&mut c.to_lowercase()).unwrap_or(c), false),
        Caps::Capitalize if word_start => (one(&mut c.to_uppercase()).unwrap_or(c), false),
        Caps::Capitalize => (c, false),
        Caps::SmallCaps if c.is_lowercase() => (one(&mut c.to_uppercase()).unwrap_or(c), true),
        Caps::SmallCaps => (c, false),
    }
}

/// Shapes `text`, split into `segments`, with the character formats `fmts`.
pub fn shape(db: &FontDb, device: Device, text: &str, segments: &[Segment], fmts: &[CharFmt]) -> Shaped {
    let mut out = Shaped {
        device,
        text: text.to_string(),
        ..Shaped::default()
    };
    for seg in segments {
        let fmt = &fmts[seg.fmt];
        let base_face = face_for(db, fmt, ScriptKind::Western);
        let base_size = draw_size(fmt, ScriptKind::Western);
        let rise = fmt.escapement / 100.0 * fmt.western.size * 20.0;
        let fi = out.font_index(&base_face, base_size);
        let simple = |kind: Kind, width: f64| Cluster {
            start: seg.start,
            end: seg.end,
            glyphs: Vec::new(),
            width,
            font: fi,
            fmt: seg.fmt,
            kind,
            rise,
        };
        match seg.kind {
            SegKind::Tab => out.clusters.push(simple(Kind::Tab, 0.0)),
            SegKind::Break => out.clusters.push(simple(Kind::Break, 0.0)),
            SegKind::Object { width, height, index } => out
                .clusters
                .push(simple(Kind::Object { width, height, index }, width)),
            SegKind::Text if fmt.hidden => out.clusters.push(simple(Kind::Hidden, 0.0)),
            SegKind::Text => shape_text(db, &mut out, seg, fmt, rise),
        }
    }
    out
}

/// Splits a text segment into runs of one face and size, and shapes each.
fn shape_text(db: &FontDb, out: &mut Shaped, seg: &Segment, fmt: &CharFmt, rise: f64) {
    let src = &out.text[seg.start..seg.end].to_string();
    // (byte start in paragraph, shown text, face, size)
    let mut runs: Vec<(usize, String, Arc<Face>, f64)> = Vec::new();
    let mut kind = ScriptKind::Western;
    let mut prev_alpha = false;
    for (i, c) in src.char_indices() {
        let k = ScriptKind::of(c);
        // Spaces and punctuation stay with the script around them.
        if k != ScriptKind::Western || c.is_alphanumeric() {
            kind = k;
        }
        let (shown, small) = transform(c, fmt.caps, !prev_alpha);
        prev_alpha = c.is_alphanumeric();
        let mut face = face_for(db, fmt, kind);
        if !c.is_whitespace()
            && !face.has_char(shown)
            && let Some(f) = db.fallback(shown, fmt.spec(kind).bold, fmt.spec(kind).italic)
        {
            face = f;
        }
        let mut size = draw_size(fmt, kind);
        if small {
            size *= 0.8;
        }
        let at = seg.start + i;
        match runs.last_mut() {
            Some((_, s, f, sz)) if Arc::ptr_eq(f, &face) && (*sz - size).abs() < 1e-9 => s.push(shown),
            _ => runs.push((at, shown.to_string(), face, size)),
        }
    }
    let mut features = vec![
        Feature::from_str("-liga").expect("feature"),
        Feature::from_str("-clig").expect("feature"),
    ];
    if !fmt.kerning {
        features.push(Feature::from_str("-kern").expect("feature"));
    }
    for (start, shown, face, size) in runs {
        let fi = out.font_index(&face, size);
        let font = out.fonts[fi].clone();
        // The shown text can differ from the source only by case mapping, which keeps every
        // character's UTF-8 length here only when we map one character to one; map offsets
        // through character positions to be safe.
        let src_offsets: Vec<usize> = out.text[start..]
            .char_indices()
            .take(shown.chars().count())
            .map(|(i, _)| start + i)
            .collect();
        let src_end = out.text[start..]
            .char_indices()
            .nth(shown.chars().count())
            .map_or(seg.end, |(i, _)| start + i)
            .min(seg.end);
        let shown_offsets: Vec<usize> = shown.char_indices().map(|(i, _)| i).collect();
        let to_src = |b: usize| -> usize {
            match shown_offsets.binary_search(&b) {
                Ok(ci) => src_offsets.get(ci).copied().unwrap_or(src_end),
                Err(ci) => src_offsets.get(ci).copied().unwrap_or(src_end),
            }
        };
        let shaper = ShaperFont::new(face.font());
        let mut buf = Buffer::new();
        buf.push_str(&shown);
        buf.guess_segment_properties();
        let _ = harfrust::shape(&shaper, &mut buf, ShapeOptions::new().features(&features));
        let infos = buf.glyph_infos().to_vec();
        let poss = buf.glyph_positions().to_vec();
        // Glyphs in logical order with their cluster's byte start.
        let mut order: Vec<usize> = (0..infos.len()).collect();
        order.sort_by_key(|&i| (infos[i].cluster, i));
        let mut cluster_starts: Vec<u32> = order.iter().map(|&i| infos[i].cluster).collect();
        cluster_starts.dedup();
        let scale = fmt.scale / 100.0;
        for (ci, &cs) in cluster_starts.iter().enumerate() {
            let ce = cluster_starts.get(ci + 1).map_or(shown.len(), |&e| e as usize);
            let text = &shown[cs as usize..ce];
            let mut glyphs = Vec::new();
            let mut x = 0.0;
            for &gi in order.iter().filter(|&&gi| infos[gi].cluster == cs) {
                let adv = font.advance(poss[gi].x_advance) * scale;
                glyphs.push(PGlyph {
                    id: infos[gi].glyph_id,
                    x: x + font.offset(poss[gi].x_offset),
                    y: -font.offset(poss[gi].y_offset),
                    advance: adv,
                });
                x += adv;
            }
            let kind = if text == " " || text == "\u{3000}" {
                Kind::Space
            } else {
                Kind::Text
            };
            out.clusters.push(Cluster {
                start: to_src(cs as usize),
                end: to_src(ce),
                glyphs,
                width: x + fmt.letter_spacing,
                font: fi,
                fmt: seg.fmt,
                kind,
                rise,
            });
        }
    }
}
