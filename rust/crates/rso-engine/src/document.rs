//! Opening, saving, converting and describing Writer documents, for every front end.

use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use rso_fonts::FontDb;
use rso_layout_text::{Compat, Options};

use rso_model_core::Element;
use rso_model_text::model::{Block, Inline, Paragraph, RowItem, TablePart, TextDocument, for_each_paragraph};
use rso_model_text::numbering::Numbering;
use rso_odf::{OdtDocument, OdtError};
use rso_odf_package::media::{TEXT, TEXT_TEMPLATE};
use serde_json::{Value, json};

/// The formats a Writer document can be read from and written to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Odt,
    Ott,
    Txt,
    Html,
    Markdown,
    /// Written only: the laid-out pages.
    Pdf,
}

impl Format {
    pub const ALL: [Format; 6] = [
        Format::Odt,
        Format::Ott,
        Format::Txt,
        Format::Html,
        Format::Markdown,
        Format::Pdf,
    ];

    /// The name used on the command line and in JSON.
    pub fn name(self) -> &'static str {
        match self {
            Format::Odt => "odt",
            Format::Ott => "ott",
            Format::Txt => "txt",
            Format::Html => "html",
            Format::Markdown => "md",
            Format::Pdf => "pdf",
        }
    }

    /// Looks a format up by name or file extension, ignoring case.
    pub fn from_name(name: &str) -> Option<Format> {
        match name.to_ascii_lowercase().trim_start_matches('.') {
            "odt" => Some(Format::Odt),
            "ott" => Some(Format::Ott),
            "txt" | "text" => Some(Format::Txt),
            "html" | "htm" | "xhtml" => Some(Format::Html),
            "md" | "markdown" => Some(Format::Markdown),
            "pdf" => Some(Format::Pdf),
            _ => None,
        }
    }

    /// The format a path's extension names.
    pub fn of_path(path: &Path) -> Option<Format> {
        path.extension()
            .and_then(|e| e.to_str())
            .and_then(Format::from_name)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum DocError {
    #[error("{path}: {source}")]
    Io { path: String, source: std::io::Error },
    #[error("can't tell the format of `{0}`; name one of odt, ott, txt, html, md, ods or ots")]
    UnknownFormat(String),
    #[error(
        "unknown format `{0}`; use one of odt, ott, txt, html, md or pdf, or for a spreadsheet ods, ots, csv or html"
    )]
    BadFormat(String),
    #[error("{path}: {source}")]
    Odt { path: String, source: OdtError },
    #[error("{path}: {source}")]
    Ods { path: String, source: rso_odf::OdsError },
    #[error("{path}: {message}")]
    Save { path: String, message: String },
    #[error("{path}: the text isn't UTF-8")]
    NotUtf8 { path: String },
    #[error("{path}: rso writes PDF but can't read it")]
    WriteOnly { path: String },
    #[error("the document has no file yet; save it with Save As first")]
    NoPath,
}

fn format_for(path: &Path, explicit: Option<&str>) -> Result<Format, DocError> {
    match explicit {
        Some(name) => Format::from_name(name).ok_or_else(|| DocError::BadFormat(name.to_string())),
        None => Format::of_path(path).ok_or_else(|| DocError::UnknownFormat(path.display().to_string())),
    }
}

/// Reads a document from bytes in a known format. Text formats become a new document.
pub fn read(bytes: &[u8], format: Format, path: &str) -> Result<OdtDocument, DocError> {
    let text = || {
        let s = std::str::from_utf8(bytes).map_err(|_| DocError::NotUtf8 {
            path: path.to_string(),
        })?;
        Ok::<_, DocError>(s.strip_prefix('\u{feff}').unwrap_or(s).to_string())
    };
    match format {
        Format::Odt | Format::Ott => OdtDocument::open(bytes).map_err(|source| DocError::Odt {
            path: path.to_string(),
            source,
        }),
        Format::Txt => {
            let mut doc = OdtDocument::new();
            let mut blocks = rso_formats::txt::import(&text()?);
            if blocks.is_empty() {
                blocks.push(Block::Para(Paragraph::new()));
            }
            let kept: Vec<Block> = doc
                .text
                .body
                .drain(..)
                .filter(|b| matches!(b, Block::Other(_)))
                .collect();
            doc.text.body = kept.into_iter().chain(blocks).collect();
            Ok(doc)
        }
        Format::Html => {
            let mut doc = OdtDocument::new();
            rso_formats::html::import(&mut doc.text, &text()?);
            Ok(doc)
        }
        Format::Markdown => {
            let mut doc = OdtDocument::new();
            rso_formats::md::import(&mut doc.text, &text()?);
            Ok(doc)
        }
        Format::Pdf => Err(DocError::WriteOnly {
            path: path.to_string(),
        }),
    }
}

/// Opens a file; `format` overrides the extension.
pub fn open(path: &Path, format: Option<&str>) -> Result<OdtDocument, DocError> {
    let fmt = format_for(path, format)?;
    let bytes = std::fs::read(path).map_err(|source| DocError::Io {
        path: path.display().to_string(),
        source,
    })?;
    read(&bytes, fmt, &path.display().to_string())
}

/// The document in a format, as bytes.
pub fn write(doc: &OdtDocument, format: Format, title: &str) -> Result<Vec<u8>, String> {
    Ok(match format {
        Format::Odt | Format::Ott => {
            // A template is the same package with the template media type (sfx2 `AsTemplate`).
            let media = if format == Format::Ott {
                TEXT_TEMPLATE
            } else {
                TEXT
            };
            if doc.package.media_type().as_deref() == Some(media) {
                doc.save().map_err(|e| e.to_string())?
            } else {
                let mut doc = doc.clone();
                doc.package.set_media_type(media);
                doc.save().map_err(|e| e.to_string())?
            }
        }
        Format::Txt => rso_formats::txt::export(&doc.text).into_bytes(),
        Format::Html => rso_formats::html::export(&doc.text, title).into_bytes(),
        Format::Markdown => rso_formats::md::export(&doc.text).into_bytes(),
        Format::Pdf => {
            let mut pages = lay_out(doc);
            pages.title = Some(title.to_string()).filter(|t| !t.is_empty());
            rso_pdf::export(&pages).map_err(|e| e.to_string())?
        }
    })
}

/// The fonts layout uses: those the system has, those in `RSO_FONT_PATH`, and the bundled ones.
pub fn fonts() -> &'static FontDb {
    static FONTS: OnceLock<FontDb> = OnceLock::new();
    FONTS.get_or_init(FontDb::new)
}

/// Lays a document out into pages, with its compatibility settings and pictures.
pub fn lay_out(doc: &OdtDocument) -> rso_scene::Document {
    let settings = doc
        .package
        .read("settings.xml")
        .ok()
        .flatten()
        .map(<[u8]>::to_vec);
    let pkg = &doc.package;
    let resources = |p: &str| pkg.read(p).ok().flatten().map(|b| Arc::new(b.to_vec()));
    let opts = Options {
        fonts: fonts(),
        resources: &resources,
        compat: Compat::from_settings(settings.as_deref()),
    };
    rso_layout_text::layout(&doc.text, &opts)
}

/// Draws pages as PNG files, `<stem>-<page>.png` in `outdir`, at `dpi`. `pages` picks some by
/// number from 1; empty means all. Returns the files written.
pub fn render(
    doc: &OdtDocument,
    outdir: &Path,
    stem: &str,
    dpi: f64,
    pages: &[usize],
) -> Result<Vec<PathBuf>, DocError> {
    let laid = lay_out(doc);
    let renderer = rso_render::Renderer::new(dpi);
    let mut written = Vec::new();
    for (i, page) in laid.pages.iter().enumerate() {
        let n = i + 1;
        if !pages.is_empty() && !pages.contains(&n) {
            continue;
        }
        let path = outdir.join(format!("{stem}-{n}.png"));
        std::fs::write(&path, renderer.render_png(page)).map_err(|source| DocError::Io {
            path: path.display().to_string(),
            source,
        })?;
        written.push(path);
    }
    Ok(written)
}

/// Saves to a file; `format` overrides the extension.
pub fn save(doc: &OdtDocument, path: &Path, format: Option<&str>) -> Result<Format, DocError> {
    let fmt = format_for(path, format)?;
    let title = document_title(doc).unwrap_or_else(|| {
        path.file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default()
    });
    let bytes = write(doc, fmt, &title).map_err(|message| DocError::Save {
        path: path.display().to_string(),
        message,
    })?;
    std::fs::write(path, bytes).map_err(|source| DocError::Io {
        path: path.display().to_string(),
        source,
    })?;
    Ok(fmt)
}

/// Converts one file to another. Returns the input and output formats.
pub fn convert(
    input: &Path,
    output: &Path,
    from: Option<&str>,
    to: Option<&str>,
) -> Result<(Format, Format), DocError> {
    let in_fmt = format_for(input, from)?;
    let doc = open(input, Some(in_fmt.name()))?;
    let out_fmt = save(&doc, output, to)?;
    Ok((in_fmt, out_fmt))
}

fn document_title(doc: &OdtDocument) -> Option<String> {
    let meta = doc.meta()?;
    let t = meta.root.child("office:meta")?.child("dc:title")?.text();
    (!t.trim().is_empty()).then_some(t)
}

/// The metadata in `meta.xml` as JSON: title, dates, statistics, keywords and user fields.
pub fn meta_json(meta_doc: Option<&rso_model_core::XmlDocument>) -> serde_json::Map<String, Value> {
    let mut meta = serde_json::Map::new();
    if let Some(m) = meta_doc
        && let Some(om) = m.root.child("office:meta")
    {
        for e in om.elements() {
            let key = e.name.split_once(':').map_or(e.name.as_str(), |(_, l)| l);
            match key {
                "document-statistic" => {
                    let stats: serde_json::Map<String, Value> = e
                        .attrs
                        .iter()
                        .map(|(k, v)| {
                            let k = k.split_once(':').map_or(k.as_str(), |(_, l)| l);
                            (
                                k.to_string(),
                                v.parse::<u64>().map_or_else(|_| json!(v), |n| json!(n)),
                            )
                        })
                        .collect();
                    meta.insert("statistics".into(), Value::Object(stats));
                }
                "user-defined" => {
                    let name = e.attr("meta:name").unwrap_or_default().to_string();
                    let entry = meta.entry("user-defined").or_insert_with(|| json!({}));
                    entry[name] = json!(e.text());
                }
                "keyword" => {
                    let entry = meta.entry("keywords").or_insert_with(|| json!([]));
                    if let Value::Array(a) = entry {
                        a.push(json!(e.text()));
                    }
                }
                "template" | "auto-reload" | "hyperlink-behaviour" => {}
                _ => {
                    meta.insert(key.to_string(), json!(e.text()));
                }
            }
        }
    }
    meta
}

/// What `rso info` and `inspect_document` report: metadata, counts and the outline.
pub fn inspect(doc: &OdtDocument, with_text: bool) -> Value {
    let text = &doc.text;
    let meta = meta_json(doc.meta().as_ref());

    let mut c = Counts::default();
    count_blocks(&text.body, &mut c);
    let mut outline = Vec::new();
    Numbering::new(text).walk(&mut |p, label| {
        if p.heading {
            let level = p
                .attrs
                .iter()
                .find(|(k, _)| k == "text:outline-level")
                .and_then(|(_, v)| v.parse::<u32>().ok())
                .unwrap_or(1);
            let label = label.filter(|l| !l.bullet).map(|l| l.text).unwrap_or_default();
            outline.push(json!({ "level": level, "label": label, "text": p.text().trim() }));
        }
    });
    let mut used_styles = std::collections::BTreeSet::new();
    for_each_paragraph(&text.body, &mut |p| {
        if let Some(s) = p.style_name() {
            let display = rso_model_text::styles::style(text, "paragraph", s)
                .and_then(|e| {
                    e.attr("style:parent-style-name")
                        .filter(|_| rso_model_text::styles::is_automatic(text, "paragraph", s))
                })
                .unwrap_or(s);
            used_styles.insert(display.replace("_20_", " "));
        }
    });

    let parts: Vec<Value> = doc
        .package
        .names()
        .map(|n| json!({ "name": n, "encrypted": doc.package.is_encrypted(n) }))
        .collect();
    let mut out = json!({
        "media_type": doc.package.media_type(),
        "meta": meta,
        "counts": {
            "paragraphs": c.paragraphs,
            "empty_paragraphs": c.empty,
            "headings": c.headings,
            "words": c.words,
            "characters": c.chars,
            "tables": c.tables,
            "lists": c.lists,
            "sections": c.sections,
            "frames": c.frames,
            "notes": c.notes,
            "fields": c.fields,
            "bookmarks": c.bookmarks,
            "hyperlinks": c.links,
            "unknown_elements": c.unknown,
        },
        "outline": outline,
        "paragraph_styles": used_styles,
        "tables": c.table_list,
        "parts": parts,
    });
    if with_text {
        out["text"] = json!(rso_formats::txt::export(text));
    }
    out
}

#[derive(Default)]
struct Counts {
    paragraphs: usize,
    empty: usize,
    headings: usize,
    words: usize,
    chars: usize,
    tables: usize,
    lists: usize,
    sections: usize,
    frames: usize,
    notes: usize,
    fields: usize,
    bookmarks: usize,
    links: usize,
    unknown: usize,
    table_list: Vec<Value>,
}

fn count_blocks(blocks: &[Block], c: &mut Counts) {
    for b in blocks {
        match b {
            Block::Para(p) => {
                c.paragraphs += 1;
                if p.heading {
                    c.headings += 1;
                }
                let t = p.text();
                if t.trim().is_empty() {
                    c.empty += 1;
                }
                c.words += t.split_whitespace().count();
                c.chars += t.chars().count();
                count_inlines(&p.content, c);
            }
            Block::List(l) => {
                c.lists += 1;
                for it in &l.items {
                    count_blocks(&it.blocks, c);
                }
            }
            Block::Table(t) => {
                c.tables += 1;
                let rows = t.rows();
                let cols = rows
                    .iter()
                    .map(|r| r.cells.iter().filter(|x| matches!(x, RowItem::Cell(_))).count())
                    .max();
                c.table_list.push(json!({
                    "name": t.name(),
                    "rows": rows.len(),
                    "columns": cols.unwrap_or(0),
                }));
                for r in rows {
                    for cell in r.cells() {
                        count_blocks(&cell.blocks, c);
                    }
                }
                for part in &t.parts {
                    if let TablePart::Other(e) = part
                        && !e.name.starts_with("table:")
                    {
                        c.unknown += 1;
                    }
                }
            }
            Block::Section(s) => {
                c.sections += 1;
                count_blocks(&s.blocks, c);
            }
            Block::Other(e) => count_element(e, c),
        }
    }
}

fn count_inlines(content: &[Inline], c: &mut Counts) {
    for i in content {
        match i {
            Inline::Span(s) => {
                if s.name == "text:a" {
                    c.links += 1;
                }
                count_inlines(&s.content, c);
            }
            Inline::Atom(e) => count_element(e, c),
            _ => {}
        }
    }
}

fn count_element(e: &Element, c: &mut Counts) {
    let n = e.name.as_str();
    match n {
        "draw:frame" | "draw:a" => c.frames += 1,
        "text:note" => c.notes += 1,
        "text:bookmark" | "text:bookmark-start" => c.bookmarks += 1,
        _ if !n.starts_with("text:")
            && !n.starts_with("draw:")
            && !n.starts_with("office:")
            && !n.starts_with("table:") =>
        {
            c.unknown += 1;
        }
        _ => {}
    }
    if is_field(n) {
        c.fields += 1;
    }
    if !matches!(n, "text:note") {
        for child in e.elements() {
            if child.is("draw:frame") || child.is("text:note") {
                count_element(child, c);
            }
        }
    }
}

fn is_field(name: &str) -> bool {
    matches!(
        name,
        "text:date"
            | "text:time"
            | "text:page-number"
            | "text:page-count"
            | "text:word-count"
            | "text:paragraph-count"
            | "text:character-count"
            | "text:author-name"
            | "text:author-initials"
            | "text:chapter"
            | "text:file-name"
            | "text:title"
            | "text:subject"
            | "text:description"
            | "text:creator"
            | "text:initial-creator"
            | "text:user-field-get"
            | "text:user-defined"
            | "text:variable-get"
            | "text:variable-set"
            | "text:sequence"
            | "text:sequence-ref"
            | "text:reference-ref"
            | "text:bookmark-ref"
            | "text:note-ref"
            | "text:placeholder"
            | "text:text-input"
            | "text:hidden-text"
            | "text:conditional-text"
            | "text:database-display"
            | "text:sender-firstname"
            | "text:sender-lastname"
    )
}

/// Every corpus-style check the CLI and tests share: does the document survive a save and reload?
pub fn round_trips(doc: &OdtDocument) -> Result<bool, String> {
    let saved = doc.save().map_err(|e| e.to_string())?;
    let back = OdtDocument::open(&saved).map_err(|e| e.to_string())?;
    Ok(paragraph_texts(&back.text) == paragraph_texts(&doc.text))
}

fn paragraph_texts(doc: &TextDocument) -> Vec<String> {
    let mut v = Vec::new();
    for_each_paragraph(&doc.body, &mut |p| v.push(p.text()));
    v
}
