//! The ODF package: the zip container, its `mimetype` and `META-INF/manifest.xml`.
//!
//! Replaces the parts of `main/package` a document filter needs. A [`Package`] keeps every part
//! it read, in order and byte for byte, so a document passes through open and save with nothing
//! lost: pictures, settings, scripts, thumbnails and parts no filter here understands all go back
//! out unchanged. Encrypted parts are kept as stored but can't be read yet.

use std::io::{Cursor, Read, Write};

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

pub const MANIFEST: &str = "META-INF/manifest.xml";
pub const MIMETYPE: &str = "mimetype";
pub const MANIFEST_NS: &str = "urn:oasis:names:tc:opendocument:xmlns:manifest:1.0";

/// Media types of the ODF documents this crate is used for.
pub mod media {
    pub const TEXT: &str = "application/vnd.oasis.opendocument.text";
    pub const TEXT_TEMPLATE: &str = "application/vnd.oasis.opendocument.text-template";
    pub const SPREADSHEET: &str = "application/vnd.oasis.opendocument.spreadsheet";
    pub const SPREADSHEET_TEMPLATE: &str = "application/vnd.oasis.opendocument.spreadsheet-template";
    /// OpenOffice.org 1.x spreadsheets (`.sxc`) and their templates (`.stc`).
    pub const SXC: &str = "application/vnd.sun.xml.calc";
    pub const SXC_TEMPLATE: &str = "application/vnd.sun.xml.calc.template";
    pub const PRESENTATION: &str = "application/vnd.oasis.opendocument.presentation";
    pub const DRAWING: &str = "application/vnd.oasis.opendocument.graphics";
    pub const XML: &str = "text/xml";
}

#[derive(Debug, thiserror::Error)]
pub enum PackageError {
    #[error("not a zip file: {0}")]
    Zip(String),
    #[error("part `{0}` is encrypted, and reading encrypted documents isn't supported yet")]
    Encrypted(String),
    #[error("the manifest can't be read: {0}")]
    Manifest(String),
    #[error("i/o: {0}")]
    Io(#[from] std::io::Error),
}

impl From<zip::result::ZipError> for PackageError {
    fn from(e: zip::result::ZipError) -> Self {
        PackageError::Zip(e.to_string())
    }
}

/// One part of the package, as stored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    pub name: String,
    pub data: Vec<u8>,
    /// Whether it was stored without compression. Kept so pictures stay stored.
    pub stored: bool,
}

/// One `manifest:file-entry`. Attributes other than the path and media type, and child elements
/// such as `manifest:encryption-data`, are kept as written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ManifestEntry {
    pub full_path: String,
    pub media_type: String,
    /// Other attributes, as `(qualified name, value)`, in their original order.
    pub attrs: Vec<(String, String)>,
    /// Child elements, as raw XML.
    pub inner: String,
}

impl ManifestEntry {
    pub fn new(full_path: &str, media_type: &str) -> Self {
        Self {
            full_path: full_path.into(),
            media_type: media_type.into(),
            attrs: Vec::new(),
            inner: String::new(),
        }
    }

    pub fn is_encrypted(&self) -> bool {
        self.inner.contains("encryption-data")
    }
}

/// An ODF package.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Package {
    parts: Vec<Part>,
    /// `manifest:version` of the root element, if any.
    pub manifest_version: Option<String>,
    pub manifest: Vec<ManifestEntry>,
}

impl Package {
    /// An empty package of the given media type, with its manifest root entry.
    pub fn new(media_type: &str) -> Self {
        let mut p = Package {
            manifest_version: Some("1.2".into()),
            ..Default::default()
        };
        p.parts.push(Part {
            name: MIMETYPE.into(),
            data: media_type.as_bytes().to_vec(),
            stored: true,
        });
        let mut root = ManifestEntry::new("/", media_type);
        root.attrs.push(("manifest:version".into(), "1.2".into()));
        p.manifest.push(root);
        p
    }

    /// Changes the package's media type: the `mimetype` part and the manifest's root entry, as
    /// saving a document as a template (or a template as a document) does.
    pub fn set_media_type(&mut self, media_type: &str) {
        if let Some(p) = self.parts.iter_mut().find(|p| p.name == MIMETYPE) {
            p.data = media_type.as_bytes().to_vec();
        } else {
            self.parts.insert(
                0,
                Part {
                    name: MIMETYPE.into(),
                    data: media_type.as_bytes().to_vec(),
                    stored: true,
                },
            );
        }
        match self.manifest.iter_mut().find(|e| e.full_path == "/") {
            Some(root) => root.media_type = media_type.to_string(),
            None => self.manifest.insert(0, ManifestEntry::new("/", media_type)),
        }
    }

    /// Reads a package from the bytes of a zip file.
    pub fn open(bytes: &[u8]) -> Result<Package, PackageError> {
        let mut zip = ZipArchive::new(Cursor::new(bytes))?;
        let mut pkg = Package::default();
        for i in 0..zip.len() {
            let mut file = zip.by_index(i)?;
            if file.is_dir() {
                continue;
            }
            let name = file.name()?.into_owned();
            if file.encrypted() {
                return Err(PackageError::Encrypted(name));
            }
            let stored = file.compression() == CompressionMethod::Stored;
            let mut data = Vec::with_capacity(file.size().min(1 << 26) as usize);
            file.read_to_end(&mut data)?;
            pkg.parts.push(Part { name, data, stored });
        }
        if let Some(m) = pkg.get(MANIFEST) {
            let (version, entries) = parse_manifest(m)?;
            pkg.manifest_version = version;
            pkg.manifest = entries;
        }
        Ok(pkg)
    }

    /// The media type: the `mimetype` part, or else the manifest's root entry.
    pub fn media_type(&self) -> Option<String> {
        if let Some(m) = self.get(MIMETYPE) {
            return Some(String::from_utf8_lossy(m).trim().to_string());
        }
        self.manifest
            .iter()
            .find(|e| e.full_path == "/")
            .map(|e| e.media_type.clone())
    }

    pub fn parts(&self) -> &[Part] {
        &self.parts
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.parts.iter().map(|p| p.name.as_str())
    }

    pub fn get(&self, name: &str) -> Option<&[u8]> {
        self.parts
            .iter()
            .find(|p| p.name == name)
            .map(|p| p.data.as_slice())
    }

    /// Whether the manifest marks this part as encrypted.
    pub fn is_encrypted(&self, name: &str) -> bool {
        self.manifest
            .iter()
            .any(|e| e.full_path == name && e.is_encrypted())
    }

    /// Reads a part, refusing encrypted ones.
    pub fn read(&self, name: &str) -> Result<Option<&[u8]>, PackageError> {
        if self.is_encrypted(name) {
            return Err(PackageError::Encrypted(name.into()));
        }
        Ok(self.get(name))
    }

    /// Adds or replaces a part. A new part gets a manifest entry with `media_type`; an existing
    /// entry keeps its own.
    pub fn set(&mut self, name: &str, data: Vec<u8>, media_type: &str) {
        if let Some(p) = self.parts.iter_mut().find(|p| p.name == name) {
            p.data = data;
        } else {
            self.parts.push(Part {
                name: name.into(),
                data,
                stored: false,
            });
        }
        if name != MIMETYPE && name != MANIFEST && !self.manifest.iter().any(|e| e.full_path == name) {
            self.manifest.push(ManifestEntry::new(name, media_type));
        }
    }

    pub fn remove(&mut self, name: &str) {
        self.parts.retain(|p| p.name != name);
        self.manifest.retain(|e| e.full_path != name);
    }

    /// Writes the package: `mimetype` first and stored, as ODF requires, then every other part
    /// in order, then a manifest that lists them.
    pub fn save(&self) -> Result<Vec<u8>, PackageError> {
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        let deflated = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        if let Some(m) = self.get(MIMETYPE) {
            zip.start_file(MIMETYPE, stored)?;
            zip.write_all(m)?;
        }
        for p in &self.parts {
            if p.name == MIMETYPE || p.name == MANIFEST {
                continue;
            }
            let opts = if p.stored { stored } else { deflated };
            zip.start_file(
                p.name.as_str(),
                opts.large_file(p.data.len() >= u32::MAX as usize),
            )?;
            zip.write_all(&p.data)?;
        }
        zip.start_file(MANIFEST, deflated)?;
        zip.write_all(&self.write_manifest())?;
        Ok(zip.finish()?.into_inner())
    }

    /// The manifest as XML. Entries whose part is gone are dropped, except the root entry and
    /// folder entries (ending in `/`), which name no part.
    pub fn write_manifest(&self) -> Vec<u8> {
        let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
        out.push_str("<manifest:manifest xmlns:manifest=\"");
        out.push_str(MANIFEST_NS);
        out.push('"');
        if let Some(v) = &self.manifest_version {
            out.push_str(&format!(" manifest:version=\"{}\"", escape(v)));
        }
        out.push_str(">\n");
        for e in &self.manifest {
            let present = e.full_path.ends_with('/') || self.get(&e.full_path).is_some();
            if !present {
                continue;
            }
            out.push_str(&format!(
                " <manifest:file-entry manifest:full-path=\"{}\" manifest:media-type=\"{}\"",
                escape(&e.full_path),
                escape(&e.media_type)
            ));
            for (k, v) in &e.attrs {
                out.push_str(&format!(" {k}=\"{}\"", escape(v)));
            }
            if e.inner.is_empty() {
                out.push_str("/>\n");
            } else {
                out.push('>');
                out.push_str(&e.inner);
                out.push_str("</manifest:file-entry>\n");
            }
        }
        out.push_str("</manifest:manifest>\n");
        out.into_bytes()
    }
}

fn escape(s: &str) -> String {
    quick_xml::escape::escape(s).into_owned()
}

fn attr_value(a: &quick_xml::events::attributes::Attribute) -> Result<String, PackageError> {
    a.normalized_value(quick_xml::XmlVersion::Implicit1_0)
        .map(|v| v.into_owned())
        .map_err(|e| PackageError::Manifest(e.to_string()))
}

fn local(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}

fn read_entry(e: &BytesStart) -> Result<ManifestEntry, PackageError> {
    let mut entry = ManifestEntry::new("", "");
    for a in e.attributes() {
        let a = a.map_err(|e| PackageError::Manifest(e.to_string()))?;
        let key: &str = a.key.as_ref();
        if key.starts_with("xmlns") {
            continue;
        }
        let v = attr_value(&a)?;
        match local(key) {
            "full-path" => entry.full_path = v,
            "media-type" => entry.media_type = v,
            other => entry.attrs.push((format!("manifest:{other}"), v)),
        }
    }
    Ok(entry)
}

/// Parses `META-INF/manifest.xml` into its version and entries.
pub fn parse_manifest(bytes: &[u8]) -> Result<(Option<String>, Vec<ManifestEntry>), PackageError> {
    let text = std::str::from_utf8(bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes))
        .map_err(|e| PackageError::Manifest(e.to_string()))?;
    let mut reader = Reader::from_str(text);
    let mut version = None;
    let mut entries = Vec::new();
    // The entry being read, and how deep inside its children the reader is.
    let mut open: Option<ManifestEntry> = None;
    let mut depth = 0usize;
    loop {
        let ev = reader
            .read_event()
            .map_err(|e| PackageError::Manifest(e.to_string()))?;
        match &ev {
            Event::Start(e) | Event::Empty(e) => {
                let is_empty = matches!(ev, Event::Empty(_));
                if let Some(entry) = open.as_mut() {
                    entry.inner.push_str(&raw_start(e, is_empty));
                    if !is_empty {
                        depth += 1;
                    }
                    continue;
                }
                match local(e.name().as_ref()) {
                    "manifest" => {
                        for a in e.attributes().flatten() {
                            let key: &str = a.key.as_ref();
                            if !key.starts_with("xmlns") && local(key) == "version" {
                                version = Some(attr_value(&a)?);
                            }
                        }
                    }
                    "file-entry" => {
                        let entry = read_entry(e)?;
                        if is_empty {
                            entries.push(entry);
                        } else {
                            open = Some(entry);
                            depth = 0;
                        }
                    }
                    _ => {}
                }
            }
            Event::End(e) => {
                if let Some(entry) = open.as_mut() {
                    if depth == 0 {
                        entries.extend(open.take());
                    } else {
                        depth -= 1;
                        let qname = e.name();
                        let name: &str = qname.as_ref();
                        entry.inner.push_str(&format!("</{name}>"));
                    }
                }
            }
            Event::Text(t) => {
                if let Some(entry) = open.as_mut() {
                    entry.inner.push_str(&escape(&t.xml10_content()));
                }
            }
            Event::GeneralRef(r) => {
                if let Some(entry) = open.as_mut() {
                    entry.inner.push_str(&format!("&{};", &*r.clone().into_inner()));
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    Ok((version, entries))
}

/// The start tag as written, attributes kept escaped as they were.
fn raw_start(e: &BytesStart, empty: bool) -> String {
    let qname = e.name();
    let name: &str = qname.as_ref();
    let mut s = format!("<{name}");
    for a in e.attributes().flatten() {
        let key: &str = a.key.as_ref();
        s.push_str(&format!(" {key}=\"{}\"", a.value));
    }
    s.push_str(if empty { "/>" } else { ">" });
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_package_saves_mimetype_first_and_stored() {
        let mut p = Package::new(media::TEXT);
        p.set("content.xml", b"<x/>".to_vec(), media::XML);
        let bytes = p.save().unwrap();
        // ODF 1.2 part 3, 3.3: the first local file header names `mimetype`, uncompressed.
        assert_eq!(&bytes[0..4], b"PK\x03\x04");
        assert_eq!(u16::from_le_bytes([bytes[8], bytes[9]]), 0, "stored");
        let name_len = u16::from_le_bytes([bytes[26], bytes[27]]) as usize;
        let extra_len = u16::from_le_bytes([bytes[28], bytes[29]]) as usize;
        assert_eq!(&bytes[30..30 + name_len], b"mimetype");
        let data = 30 + name_len + extra_len;
        assert_eq!(&bytes[data..data + media::TEXT.len()], media::TEXT.as_bytes());

        let back = Package::open(&bytes).unwrap();
        assert_eq!(back.media_type().as_deref(), Some(media::TEXT));
        assert_eq!(back.get("content.xml"), Some(&b"<x/>"[..]));
        let paths: Vec<_> = back.manifest.iter().map(|e| e.full_path.as_str()).collect();
        assert_eq!(paths, ["/", "content.xml"]);
    }

    #[test]
    fn manifest_entries_keep_their_encryption_data() {
        let xml = br#"<?xml version="1.0" encoding="UTF-8"?>
<manifest:manifest xmlns:manifest="urn:oasis:names:tc:opendocument:xmlns:manifest:1.0" manifest:version="1.2">
 <manifest:file-entry manifest:full-path="/" manifest:version="1.2" manifest:media-type="application/vnd.oasis.opendocument.text"/>
 <manifest:file-entry manifest:full-path="content.xml" manifest:media-type="text/xml" manifest:size="10"><manifest:encryption-data manifest:checksum-type="SHA1/1K" manifest:checksum="abc"><manifest:algorithm manifest:algorithm-name="Blowfish CFB" manifest:initialisation-vector="xyz"/></manifest:encryption-data></manifest:file-entry>
</manifest:manifest>"#;
        let (version, entries) = parse_manifest(xml).unwrap();
        assert_eq!(version.as_deref(), Some("1.2"));
        assert_eq!(entries.len(), 2);
        assert_eq!(
            entries[0].attrs,
            [("manifest:version".to_string(), "1.2".to_string())]
        );
        assert!(entries[1].is_encrypted());
        assert!(
            entries[1]
                .inner
                .contains(r#"manifest:algorithm-name="Blowfish CFB""#)
        );

        let mut p = Package::new(media::TEXT);
        p.manifest = entries;
        p.set("content.xml", b"secret".to_vec(), media::XML);
        assert!(p.is_encrypted("content.xml"));
        assert!(p.read("content.xml").is_err());
        let written = String::from_utf8(p.write_manifest()).unwrap();
        assert!(written.contains("manifest:checksum=\"abc\""), "{written}");
    }
}
