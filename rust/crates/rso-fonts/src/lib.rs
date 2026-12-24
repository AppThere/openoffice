//! Font database, fallback rules and metric-compatible substitution.
//!
//! Layout needs the same font metrics on every machine, or a document breaks its lines and pages
//! differently from one computer to the next. So the database starts from fonts it carries
//! itself: Tinos, Arimo and Cousine, the Chrome OS core fonts that Apache OpenOffice also ships
//! (`main/more_fonts`, croscorefonts 1.31.0, Apache-2.0). They have the same metrics as Times New
//! Roman, Arial and Courier New, and [`substitutes`] maps those names and their look-alikes to
//! them, the way fontconfig's metric aliases do for AOO on Linux.
//!
//! Other fonts come from folders: the ones named in `RSO_FONT_PATH`, then the system's font
//! folders unless `RSO_NO_SYSTEM_FONTS` is set. [`FontDb::bundled`] uses only the carried fonts,
//! which is what tests use.
//!
//! Ported in spirit from `main/vcl/source/gdi/outdev3.cxx` (font substitution and fallback) and
//! `main/vcl/generic/glyphs/gcach_ftyp.cxx` (font metrics).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use skrifa::raw::{FontRef, TableProvider};

/// Font file contents, shared without copying.
pub type Bytes = Arc<dyn AsRef<[u8]> + Send + Sync>;

/// One font in a font file.
#[derive(Clone)]
pub struct FontData {
    pub bytes: Bytes,
    /// The font's index in a collection (`.ttc`); 0 otherwise.
    pub index: u32,
    /// Unique per loaded face, so renderers and exporters can cache by it.
    pub id: u32,
}

impl FontData {
    pub fn data(&self) -> &[u8] {
        (*self.bytes).as_ref()
    }
}

impl std::fmt::Debug for FontData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "FontData#{}", self.id)
    }
}

/// A face's metrics in font units.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Metrics {
    pub units_per_em: u16,
    /// Above the baseline, positive.
    pub ascent: i32,
    /// Below the baseline, positive.
    pub descent: i32,
    /// Extra space between lines the font asks for (`hhea` line gap).
    pub line_gap: i32,
    pub underline_position: i32,
    pub underline_thickness: i32,
    pub strikeout_position: i32,
    pub strikeout_thickness: i32,
    pub x_height: i32,
}

/// A loaded face: its data, names and metrics.
pub struct Face {
    pub data: FontData,
    pub family: String,
    pub bold: bool,
    pub italic: bool,
    pub metrics: Metrics,
    font: skrifa::Font,
    advances: Vec<u16>,
}

impl std::fmt::Debug for Face {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Face({} b={} i={})", self.family, self.bold, self.italic)
    }
}

impl Face {
    /// The font for shaping (harfrust) and drawing (skrifa); both read the same model.
    pub fn font(&self) -> &skrifa::Font {
        &self.font
    }

    /// The glyph for `c`, if the face has one.
    pub fn glyph(&self, c: char) -> Option<u32> {
        self.font
            .charmap()
            .map_unicode(c)
            .map(|g| g.to_u32())
            .filter(|g| *g != 0)
    }

    /// Whether the face has a glyph for `c`.
    pub fn has_char(&self, c: char) -> bool {
        self.glyph(c).is_some()
    }

    /// Unhinted advance of a glyph in font units.
    pub fn advance(&self, glyph: u32) -> i32 {
        let i = (glyph as usize).min(self.advances.len().saturating_sub(1));
        self.advances.get(i).copied().unwrap_or(0) as i32
    }
}

static NEXT_ID: AtomicU32 = AtomicU32::new(1);

/// Loads one face. `None` if the data holds no usable font at `index`.
pub fn load_face(bytes: Bytes, index: u32) -> Option<Face> {
    let data = (*bytes).as_ref();
    let raw = FontRef::from_index(data, index).ok()?;
    let head = raw.head().ok()?;
    let hhea = raw.hhea().ok()?;
    let os2 = raw.os2().ok();
    let post = raw.post().ok();
    let (family, sub) = names(&raw);
    let mac_style = head.mac_style().bits();
    let (bold, italic) = match &os2 {
        Some(o) => {
            let sel = o.fs_selection().bits();
            (sel & 0x20 != 0 || o.us_weight_class() >= 600, sel & 0x01 != 0)
        }
        None => (mac_style & 1 != 0, mac_style & 2 != 0),
    };
    let lower = sub.to_ascii_lowercase();
    let bold = bold || lower.contains("bold");
    let italic = italic || lower.contains("italic") || lower.contains("oblique");
    let (mut ascent, mut descent) = (
        hhea.ascender().to_i16() as i32,
        -(hhea.descender().to_i16() as i32),
    );
    if ascent == 0
        && descent == 0
        && let Some(o) = &os2
    {
        ascent = o.us_win_ascent() as i32;
        descent = o.us_win_descent() as i32;
    }
    let metrics = Metrics {
        units_per_em: head.units_per_em(),
        ascent,
        descent,
        line_gap: hhea.line_gap().to_i16() as i32,
        underline_position: post
            .as_ref()
            .map(|p| p.underline_position().to_i16() as i32)
            .unwrap_or(-100),
        underline_thickness: post
            .as_ref()
            .map(|p| p.underline_thickness().to_i16() as i32)
            .unwrap_or(50),
        strikeout_position: os2
            .as_ref()
            .map(|o| o.y_strikeout_position() as i32)
            .unwrap_or(300),
        strikeout_thickness: os2.as_ref().map(|o| o.y_strikeout_size() as i32).unwrap_or(50),
        x_height: os2
            .as_ref()
            .and_then(|o| o.sx_height())
            .map(|h| h as i32)
            .unwrap_or(0),
    };
    let mut advances: Vec<u16> = Vec::new();
    if let Ok(hmtx) = raw.hmtx() {
        advances = hmtx.h_metrics().iter().map(|m| m.advance()).collect();
    }
    let font = skrifa::Font::new(bytes.clone(), index)?;
    Some(Face {
        data: FontData {
            bytes,
            index,
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
        },
        family,
        bold,
        italic,
        metrics,
        font,
        advances,
    })
}

/// The family and subfamily names (typographic ones when present).
fn names(raw: &FontRef<'_>) -> (String, String) {
    let Ok(name) = raw.name() else {
        return (String::new(), String::new());
    };
    let get = |id: u16| -> Option<String> {
        let mut fallback = None;
        for rec in name.name_record() {
            if rec.name_id().to_u16() != id {
                continue;
            }
            let Ok(s) = rec.string(name.string_data()) else {
                continue;
            };
            let s: String = s.chars().collect();
            if rec.platform_id() == 3 && rec.language_id() == 0x409 {
                return Some(s);
            }
            fallback.get_or_insert(s);
        }
        fallback
    };
    let family = get(16).or_else(|| get(1)).unwrap_or_default();
    let sub = get(17).or_else(|| get(2)).unwrap_or_default();
    (family, sub)
}

/// The families a font name may be replaced by when it isn't installed, metric-compatible ones
/// first. Mirrors fontconfig's `30-metric-aliases.conf`, which AOO relies on under Linux, and
/// AOO's own Carlito and Caladea aliases (`main/more_fonts/fonts/fc_local.conf`).
pub fn substitutes(family: &str) -> &'static [&'static str] {
    const SERIF: &[&str] = &[
        "times new roman",
        "times",
        "tinos",
        "liberation serif",
        "thorndale",
        "thorndale amt",
        "nimbus roman",
        "nimbus roman no9 l",
        "timesnewroman",
        "times new roman ps",
    ];
    const SANS: &[&str] = &[
        "arial",
        "helvetica",
        "arimo",
        "liberation sans",
        "albany",
        "albany amt",
        "nimbus sans",
        "nimbus sans l",
        "helvetica neue",
    ];
    const MONO: &[&str] = &[
        "courier new",
        "courier",
        "cousine",
        "liberation mono",
        "cumberland",
        "cumberland amt",
        "nimbus mono",
        "nimbus mono l",
        "nimbus mono ps",
    ];
    let f = family.trim().to_ascii_lowercase();
    if SERIF.contains(&f.as_str()) {
        &["Tinos", "Liberation Serif", "Times New Roman"]
    } else if SANS.contains(&f.as_str()) {
        &["Arimo", "Liberation Sans", "Arial"]
    } else if MONO.contains(&f.as_str()) {
        &["Cousine", "Liberation Mono", "Courier New"]
    } else if f == "calibri" {
        &["Carlito"]
    } else if f == "cambria" {
        &["Caladea"]
    } else {
        &[]
    }
}

/// The generic kind of a family, from `style:font-family-generic`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Generic {
    Roman,
    Swiss,
    Modern,
    Other,
}

impl Generic {
    pub fn from_odf(s: Option<&str>) -> Generic {
        match s {
            Some("roman") => Generic::Roman,
            Some("swiss") => Generic::Swiss,
            Some("modern") => Generic::Modern,
            _ => Generic::Other,
        }
    }

    /// Families to try for this generic kind when a font isn't found: AOO's own DejaVu fonts
    /// when they are loaded, as fontconfig picks them, else the carried fonts.
    fn defaults(self) -> &'static [&'static str] {
        match self {
            Generic::Roman => &["DejaVu Serif", "Tinos"],
            Generic::Modern => &["DejaVu Sans Mono", "Cousine"],
            Generic::Swiss | Generic::Other => &["DejaVu Sans", "Arimo"],
        }
    }
}

macro_rules! bundled {
    ($($file:literal),* $(,)?) => {
        &[$(include_bytes!(concat!("../fonts/", $file)) as &[u8]),*]
    };
}

/// The fonts the crate carries.
const BUNDLED: &[&[u8]] = bundled![
    "Tinos-Regular.ttf",
    "Tinos-Bold.ttf",
    "Tinos-Italic.ttf",
    "Tinos-BoldItalic.ttf",
    "Arimo-Regular.ttf",
    "Arimo-Bold.ttf",
    "Arimo-Italic.ttf",
    "Arimo-BoldItalic.ttf",
    "Cousine-Regular.ttf",
    "Cousine-Bold.ttf",
    "Cousine-Italic.ttf",
    "Cousine-BoldItalic.ttf",
];

/// A font file found in a folder, loaded when first asked for.
struct Entry {
    family: String,
    bold: bool,
    italic: bool,
    path: Option<PathBuf>,
    bytes: Option<Bytes>,
    index: u32,
    face: OnceLock<Option<Arc<Face>>>,
}

impl Entry {
    fn face(&self) -> Option<Arc<Face>> {
        self.face
            .get_or_init(|| {
                let bytes = match (&self.bytes, &self.path) {
                    (Some(b), _) => b.clone(),
                    (None, Some(p)) => Arc::new(std::fs::read(p).ok()?) as Bytes,
                    _ => return None,
                };
                load_face(bytes, self.index).map(Arc::new)
            })
            .clone()
    }

    fn loaded(face: Face, bytes: Bytes) -> Entry {
        Entry {
            family: face.family.clone(),
            bold: face.bold,
            italic: face.italic,
            path: None,
            bytes: Some(bytes),
            index: face.data.index,
            face: OnceLock::from(Some(Arc::new(face))),
        }
    }
}

type CacheKey = (String, bool, bool, Generic);

type FallbackCache = HashMap<(char, bool, bool), Option<Arc<Face>>>;

/// The fonts layout can use.
pub struct FontDb {
    entries: Vec<Entry>,
    system: bool,
    system_loaded: OnceLock<Vec<Entry>>,
    cache: Mutex<HashMap<CacheKey, Arc<Face>>>,
    fallback_cache: Mutex<FallbackCache>,
}

impl std::fmt::Debug for FontDb {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "FontDb({} faces)", self.entries.len())
    }
}

impl FontDb {
    /// Only the carried fonts: the same result on every machine.
    pub fn bundled() -> FontDb {
        let mut entries = Vec::new();
        for data in BUNDLED {
            let bytes: Bytes = Arc::new(*data);
            if let Some(face) = load_face(bytes.clone(), 0) {
                entries.push(Entry::loaded(face, bytes));
            }
        }
        FontDb {
            entries,
            system: false,
            system_loaded: OnceLock::new(),
            cache: Mutex::default(),
            fallback_cache: Mutex::default(),
        }
    }

    /// The carried fonts, then `RSO_FONT_PATH`'s folders, then the system's fonts unless
    /// `RSO_NO_SYSTEM_FONTS` is set.
    pub fn new() -> FontDb {
        let mut db = FontDb::bundled();
        if let Some(paths) = std::env::var_os("RSO_FONT_PATH") {
            for dir in std::env::split_paths(&paths) {
                db.add_dir(&dir);
            }
        }
        db.system = std::env::var_os("RSO_NO_SYSTEM_FONTS").is_none();
        db
    }

    /// Adds every font file in `dir` and its subfolders. Faces load when first used.
    pub fn add_dir(&mut self, dir: &Path) {
        let mut found = Vec::new();
        scan(dir, &mut found, 0);
        self.entries.extend(found);
    }

    /// Adds one font from memory.
    pub fn add_bytes(&mut self, bytes: Bytes) {
        if let Some(face) = load_face(bytes.clone(), 0) {
            self.entries.push(Entry::loaded(face, bytes));
        }
    }

    fn system_entries(&self) -> &[Entry] {
        if !self.system {
            return &[];
        }
        self.system_loaded.get_or_init(|| {
            let mut found = Vec::new();
            for dir in system_dirs() {
                scan(&dir, &mut found, 0);
            }
            found
        })
    }

    fn find_in<'a>(entries: &'a [Entry], family: &str, bold: bool, italic: bool) -> Option<&'a Entry> {
        let score = |e: &Entry| (e.bold != bold) as u8 * 2 + (e.italic != italic) as u8;
        entries
            .iter()
            .filter(|e| e.family.eq_ignore_ascii_case(family))
            .min_by_key(|e| score(e))
    }

    fn find(&self, family: &str, bold: bool, italic: bool) -> Option<Arc<Face>> {
        Self::find_in(&self.entries, family, bold, italic)
            .or_else(|| Self::find_in(self.system_entries(), family, bold, italic))
            .and_then(Entry::face)
    }

    /// The face for a family name: a metric-compatible substitute, else the family itself, else
    /// a default for its generic kind. Always returns a face.
    pub fn resolve(&self, family: &str, generic: Generic, bold: bool, italic: bool) -> Arc<Face> {
        let key = (family.to_ascii_lowercase(), bold, italic, generic);
        if let Some(f) = self.cache.lock().unwrap().get(&key) {
            return f.clone();
        }
        let mut tried: Vec<&str> = Vec::new();
        // A metric-compatible substitute comes before the named font itself, so a document set in
        // Times New Roman lays out the same where Times New Roman is installed and where it isn't.
        for part in family.split([',', ';']) {
            let p = part.trim().trim_matches(['\'', '"']);
            if !p.is_empty() {
                tried.extend(substitutes(p));
                tried.push(p);
            }
        }
        let kind = match generic {
            Generic::Other => guess_generic(family),
            g => g,
        };
        tried.extend(kind.defaults());
        let face = tried
            .iter()
            .find_map(|f| self.find(f, bold, italic))
            .or_else(|| self.entries.iter().find_map(Entry::face))
            .expect("the carried fonts are always there");
        self.cache.lock().unwrap().insert(key, face.clone());
        face
    }

    /// A face that has a glyph for `c`, for text the chosen face can't show.
    pub fn fallback(&self, c: char, bold: bool, italic: bool) -> Option<Arc<Face>> {
        if let Some(f) = self.fallback_cache.lock().unwrap().get(&(c, bold, italic)) {
            return f.clone();
        }
        let pick = |entries: &[Entry]| -> Option<Arc<Face>> {
            let mut best: Option<(u8, Arc<Face>)> = None;
            for e in entries {
                let score = (e.bold != bold) as u8 * 2 + (e.italic != italic) as u8;
                if best.as_ref().is_some_and(|(s, _)| *s <= score) {
                    continue;
                }
                if let Some(f) = e.face()
                    && f.has_char(c)
                {
                    best = Some((score, f));
                    if score == 0 {
                        break;
                    }
                }
            }
            best.map(|(_, f)| f)
        };
        let face = pick(&self.entries).or_else(|| pick(self.system_entries()));
        self.fallback_cache
            .lock()
            .unwrap()
            .insert((c, bold, italic), face.clone());
        face
    }
}

impl Default for FontDb {
    fn default() -> Self {
        FontDb::new()
    }
}

fn guess_generic(family: &str) -> Generic {
    let f = family.to_ascii_lowercase();
    if f.contains("mono") || f.contains("courier") || f.contains("typewriter") {
        Generic::Modern
    } else if (f.contains("serif") && !f.contains("sans")) || f.contains("roman") || f.contains("times") {
        Generic::Roman
    } else {
        Generic::Swiss
    }
}

fn system_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if cfg!(target_os = "windows") {
        if let Some(w) = std::env::var_os("WINDIR") {
            dirs.push(PathBuf::from(w).join("Fonts"));
        }
        if let Some(l) = std::env::var_os("LOCALAPPDATA") {
            dirs.push(PathBuf::from(l).join("Microsoft").join("Windows").join("Fonts"));
        }
    } else if cfg!(target_os = "android") {
        dirs.push("/system/fonts".into());
    } else if cfg!(target_os = "ios") {
        // Readable by apps, though the sandbox hides the rest of /System.
        dirs.push("/System/Library/Fonts".into());
    } else if cfg!(target_os = "macos") {
        dirs.push("/System/Library/Fonts".into());
        dirs.push("/Library/Fonts".into());
        if let Some(h) = std::env::var_os("HOME") {
            dirs.push(PathBuf::from(h).join("Library/Fonts"));
        }
    } else {
        dirs.push("/usr/share/fonts".into());
        dirs.push("/usr/local/share/fonts".into());
        if let Some(h) = std::env::var_os("HOME") {
            dirs.push(PathBuf::from(&h).join(".fonts"));
            dirs.push(PathBuf::from(h).join(".local/share/fonts"));
        }
    }
    dirs
}

fn scan(dir: &Path, out: &mut Vec<Entry>, depth: usize) {
    if depth > 8 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut paths: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    paths.sort();
    for p in paths {
        if p.is_dir() {
            scan(&p, out, depth + 1);
            continue;
        }
        let ext = p
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !matches!(ext.as_str(), "ttf" | "otf" | "ttc" | "otc") {
            continue;
        }
        let Ok(bytes) = std::fs::read(&p) else { continue };
        let count = match skrifa::raw::FileRef::new(&bytes) {
            Ok(skrifa::raw::FileRef::Collection(c)) => c.len(),
            Ok(_) => 1,
            Err(_) => 0,
        };
        for index in 0..count {
            let Ok(raw) = FontRef::from_index(&bytes, index) else {
                continue;
            };
            let (family, sub) = names(&raw);
            if family.is_empty() {
                continue;
            }
            let (mut bold, mut italic) = (false, false);
            if let Ok(o) = raw.os2() {
                let sel = o.fs_selection().bits();
                bold = sel & 0x20 != 0 || o.us_weight_class() >= 600;
                italic = sel & 0x01 != 0;
            }
            let s = sub.to_ascii_lowercase();
            bold |= s.contains("bold");
            italic |= s.contains("italic") || s.contains("oblique");
            out.push(Entry {
                family,
                bold,
                italic,
                path: Some(p.clone()),
                bytes: None,
                index,
                face: OnceLock::new(),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_new_roman_is_tinos() {
        let db = FontDb::bundled();
        let f = db.resolve("Times New Roman", Generic::Roman, false, false);
        assert_eq!(f.family, "Tinos");
        assert_eq!(f.metrics.units_per_em, 2048);
        assert_eq!((f.metrics.ascent, f.metrics.descent), (1825, 443));
        let b = db.resolve("Arial", Generic::Other, true, true);
        assert_eq!((b.family.as_str(), b.bold, b.italic), ("Arimo", true, true));
        assert!(b.has_char('A'));
    }

    #[test]
    fn unknown_family_falls_back_by_kind() {
        let db = FontDb::bundled();
        assert_eq!(
            db.resolve("Nowhere Mono", Generic::Other, false, false).family,
            "Cousine"
        );
        assert_eq!(
            db.resolve("Nowhere", Generic::Roman, false, false).family,
            "Tinos"
        );
    }
}
