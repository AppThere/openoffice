//! Reading and writing ODF XML parts as [`XmlDocument`] trees.
//!
//! Every element and attribute name is rewritten to the usual ODF prefix for its namespace
//! (`text:p`, `fo:color`), whatever prefix the file used, so the rest of the code can match on
//! names. A namespace that isn't in the table keeps the file's own prefix (renamed `ns1`, `ns2`…
//! if that prefix is already taken). Every namespace the file declared is declared again on the
//! root element when the part is written, so prefixes used inside attribute values, such as
//! `ooow:` in a formula, still resolve.
//!
//! Ported in spirit from `main/xmloff/source/core/xmltoken.cxx` and `nmspmap.cxx`.

use quick_xml::Reader;
use quick_xml::events::Event;
use quick_xml::events::attributes::Attribute;
use quick_xml::name::QName;
use rso_model_core::{Element, Node, XmlDocument};
use std::borrow::Cow;

/// The XML namespace, which never needs declaring.
pub const XML_NS: &str = "http://www.w3.org/XML/1998/namespace";

/// The usual prefix for each namespace an ODF file uses, in the order AOO declares them.
pub const NAMESPACES: &[(&str, &str)] = &[
    ("office", "urn:oasis:names:tc:opendocument:xmlns:office:1.0"),
    ("style", "urn:oasis:names:tc:opendocument:xmlns:style:1.0"),
    ("text", "urn:oasis:names:tc:opendocument:xmlns:text:1.0"),
    ("table", "urn:oasis:names:tc:opendocument:xmlns:table:1.0"),
    ("draw", "urn:oasis:names:tc:opendocument:xmlns:drawing:1.0"),
    (
        "fo",
        "urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0",
    ),
    ("xlink", "http://www.w3.org/1999/xlink"),
    ("dc", "http://purl.org/dc/elements/1.1/"),
    ("meta", "urn:oasis:names:tc:opendocument:xmlns:meta:1.0"),
    ("number", "urn:oasis:names:tc:opendocument:xmlns:datastyle:1.0"),
    (
        "presentation",
        "urn:oasis:names:tc:opendocument:xmlns:presentation:1.0",
    ),
    ("svg", "urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0"),
    ("chart", "urn:oasis:names:tc:opendocument:xmlns:chart:1.0"),
    ("dr3d", "urn:oasis:names:tc:opendocument:xmlns:dr3d:1.0"),
    ("math", "http://www.w3.org/1998/Math/MathML"),
    ("form", "urn:oasis:names:tc:opendocument:xmlns:form:1.0"),
    ("script", "urn:oasis:names:tc:opendocument:xmlns:script:1.0"),
    ("config", "urn:oasis:names:tc:opendocument:xmlns:config:1.0"),
    ("ooo", "http://openoffice.org/2004/office"),
    ("ooow", "http://openoffice.org/2004/writer"),
    ("oooc", "http://openoffice.org/2004/calc"),
    ("dom", "http://www.w3.org/2001/xml-events"),
    ("xforms", "http://www.w3.org/2002/xforms"),
    ("xsd", "http://www.w3.org/2001/XMLSchema"),
    ("xsi", "http://www.w3.org/2001/XMLSchema-instance"),
    ("rpt", "http://openoffice.org/2005/report"),
    ("of", "urn:oasis:names:tc:opendocument:xmlns:of:1.2"),
    ("xhtml", "http://www.w3.org/1999/xhtml"),
    ("grddl", "http://www.w3.org/2003/g/data-view#"),
    ("officeooo", "http://openoffice.org/2009/office"),
    ("tableooo", "http://openoffice.org/2009/table"),
    ("drawooo", "http://openoffice.org/2010/draw"),
    ("textooo", "http://openoffice.org/2013/office"),
    (
        "calcext",
        "urn:org:documentfoundation:names:experimental:calc:xmlns:calcext:1.0",
    ),
    (
        "loext",
        "urn:org:documentfoundation:names:experimental:office:xmlns:loext:1.0",
    ),
    (
        "field",
        "urn:openoffice:names:experimental:ooo-ms-interop:xmlns:field:1.0",
    ),
    (
        "formx",
        "urn:openoffice:names:experimental:ooxml-odf-interop:xmlns:form:1.0",
    ),
    ("css3t", "http://www.w3.org/TR/css3-text/"),
    ("anim", "urn:oasis:names:tc:opendocument:xmlns:animation:1.0"),
    (
        "smil",
        "urn:oasis:names:tc:opendocument:xmlns:smil-compatible:1.0",
    ),
    ("db", "urn:oasis:names:tc:opendocument:xmlns:database:1.0"),
    ("manifest", "urn:oasis:names:tc:opendocument:xmlns:manifest:1.0"),
];

/// The namespace URI for a standard prefix.
pub fn uri_of(prefix: &str) -> Option<&'static str> {
    NAMESPACES.iter().find(|(p, _)| *p == prefix).map(|(_, u)| *u)
}

fn standard_prefix(uri: &str) -> Option<&'static str> {
    NAMESPACES.iter().find(|(_, u)| *u == uri).map(|(p, _)| *p)
}

/// Why a part couldn't be read.
#[derive(Debug, thiserror::Error)]
pub enum XmlError {
    #[error("XML is not well formed at byte {pos}: {msg}")]
    Syntax { pos: u64, msg: String },
    #[error("XML part is not UTF-8")]
    Encoding,
    #[error("XML part has no root element")]
    NoRoot,
    #[error("namespace prefix `{0}` is not declared")]
    UndeclaredPrefix(String),
}

/// Prefix bindings as the reader goes deeper: each entry is one element's declarations.
struct Scopes {
    stack: Vec<Vec<(String, String)>>,
}

impl Scopes {
    fn resolve(&self, prefix: &str) -> Option<&str> {
        if prefix == "xml" {
            return Some(XML_NS);
        }
        self.stack
            .iter()
            .rev()
            .flat_map(|s| s.iter().rev())
            .find(|(p, _)| p == prefix)
            .map(|(_, u)| u.as_str())
    }
}

/// Picks the output prefix for each namespace URI, the same for the whole part.
#[derive(Default)]
struct PrefixMap {
    /// `(output prefix, URI)` in the order they were first met.
    bound: Vec<(String, String)>,
}

impl PrefixMap {
    fn prefix_for(&mut self, uri: &str, wanted: &str) -> String {
        if uri == XML_NS {
            return "xml".into();
        }
        if let Some((p, _)) = self.bound.iter().find(|(_, u)| u == uri) {
            return p.clone();
        }
        let taken = |m: &Self, p: &str| {
            m.bound.iter().any(|(q, _)| q == p) || (standard_prefix(uri) != Some(p) && uri_of(p).is_some())
        };
        let mut p = match standard_prefix(uri) {
            Some(std) if !self.bound.iter().any(|(q, _)| q == std) => std.to_string(),
            _ => wanted.to_string(),
        };
        if p.is_empty() || p == "xml" || p == "xmlns" || taken(self, &p) {
            let mut n = 1;
            loop {
                let cand = format!("ns{n}");
                if !taken(self, &cand) {
                    p = cand;
                    break;
                }
                n += 1;
            }
        }
        self.bound.push((p.clone(), uri.to_string()));
        p
    }
}

impl PrefixMap {
    /// Keeps a second prefix for a URI that already has one.
    ///
    /// RDFa CURIEs such as `[bar:foo]` name prefixes inside attribute values,
    /// so a prefix the file declared has to stay declared even when another
    /// prefix already stands for the same namespace.
    fn keep_alias(&mut self, prefix: &str, uri: &str) {
        if prefix.is_empty()
            || prefix == "xml"
            || prefix == "xmlns"
            || self.bound.iter().any(|(q, _)| q == prefix)
            || uri_of(prefix).is_some_and(|u| u != uri)
        {
            return;
        }
        self.bound.push((prefix.to_string(), uri.to_string()));
    }
}

fn split(qname: &str) -> (&str, &str) {
    match qname.split_once(':') {
        Some((p, l)) => (p, l),
        None => ("", qname),
    }
}

fn syntax(reader: &Reader<&[u8]>, e: impl std::fmt::Display) -> XmlError {
    XmlError::Syntax {
        pos: reader.buffer_position(),
        msg: e.to_string(),
    }
}

fn attr_value(a: &Attribute<'_>) -> Result<String, String> {
    a.normalized_value(quick_xml::XmlVersion::Implicit1_0)
        .map(Cow::into_owned)
        .map_err(|e| e.to_string())
}

/// Reads one XML part.
pub fn parse(bytes: &[u8]) -> Result<XmlDocument, XmlError> {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    std::str::from_utf8(bytes).map_err(|_| XmlError::Encoding)?;
    let mut reader = Reader::from_reader(bytes);
    reader.config_mut().expand_empty_elements = false;
    let mut scopes = Scopes { stack: Vec::new() };
    let mut map = PrefixMap::default();
    let mut stack: Vec<Element> = Vec::new();
    let mut root: Option<Element> = None;

    // Appends text to the open element, joining it with text just before.
    fn push_text(stack: &mut [Element], s: &str) {
        if let Some(top) = stack.last_mut() {
            if let Some(Node::Text(t)) = top.children.last_mut() {
                t.push_str(s);
            } else {
                top.children.push(Node::Text(s.to_string()));
            }
        }
    }

    loop {
        let ev = reader.read_event().map_err(|e| syntax(&reader, e))?;
        match ev {
            Event::Start(ref e) | Event::Empty(ref e) => {
                let empty = matches!(ev, Event::Empty(_));
                let mut decls = Vec::new();
                let mut raw_attrs = Vec::new();
                for a in e.attributes() {
                    let a = a.map_err(|err| syntax(&reader, err))?;
                    let key: &str = a.key.as_ref();
                    let value = attr_value(&a).map_err(|m| syntax(&reader, m))?;
                    if key == "xmlns" {
                        decls.push((String::new(), value));
                    } else if let Some(p) = key.strip_prefix("xmlns:") {
                        decls.push((p.to_string(), value));
                    } else {
                        raw_attrs.push((key.to_string(), value));
                    }
                }
                // Bind every declared namespace now, so the output keeps them all in order.
                for (p, u) in &decls {
                    if !u.is_empty() {
                        map.prefix_for(u, p);
                        map.keep_alias(p, u);
                    }
                }
                scopes.stack.push(decls);
                let qname = e.name();
                let name = qualify(qname, &scopes, &mut map, true)?;
                let mut el = Element::new(name);
                for (k, v) in raw_attrs {
                    let (p, _) = split(&k);
                    let name = if p.is_empty() {
                        k
                    } else {
                        qualify(QName(&k), &scopes, &mut map, false)?
                    };
                    el.attrs.push((name, v));
                }
                if empty {
                    scopes.stack.pop();
                    close(el, &mut stack, &mut root);
                } else {
                    stack.push(el);
                }
            }
            Event::End(_) => {
                scopes.stack.pop();
                if let Some(el) = stack.pop() {
                    close(el, &mut stack, &mut root);
                }
            }
            Event::Text(t) => push_text(&mut stack, &t.xml10_content()),
            Event::CData(c) => push_text(&mut stack, &c.xml10_content()),
            Event::GeneralRef(r) => {
                let s = if r.is_char_ref() {
                    match r.resolve_char_ref().map_err(|e| syntax(&reader, e))? {
                        Some(c) => c.to_string(),
                        None => String::new(),
                    }
                } else {
                    match r.xml10_content().as_ref() {
                        "amp" => "&".into(),
                        "lt" => "<".into(),
                        "gt" => ">".into(),
                        "quot" => "\"".into(),
                        "apos" => "'".into(),
                        other => return Err(syntax(&reader, format!("unknown entity &{other};"))),
                    }
                };
                push_text(&mut stack, &s);
            }
            Event::Comment(c) => {
                if let Some(top) = stack.last_mut() {
                    top.children.push(Node::Comment(c.xml10_content().into_owned()));
                }
            }
            Event::PI(p) => {
                if let Some(top) = stack.last_mut() {
                    top.children.push(Node::Pi(p.into_inner().into_owned()));
                }
            }
            Event::Decl(_) | Event::DocType(_) => {}
            Event::Eof => break,
        }
    }
    let root = root.ok_or(XmlError::NoRoot)?;
    Ok(XmlDocument {
        namespaces: map.bound,
        root,
    })
}

fn close(el: Element, stack: &mut [Element], root: &mut Option<Element>) {
    match stack.last_mut() {
        Some(parent) => parent.children.push(Node::Element(el)),
        None => {
            if root.is_none() {
                *root = Some(el);
            }
        }
    }
}

fn qualify(
    qname: QName<'_>,
    scopes: &Scopes,
    map: &mut PrefixMap,
    element: bool,
) -> Result<String, XmlError> {
    let q: &str = qname.as_ref();
    let (p, local) = split(q);
    if p.is_empty() && !element {
        return Ok(local.to_string());
    }
    let uri = match scopes.resolve(p) {
        Some(u) if !u.is_empty() => u.to_string(),
        // An element with no prefix and no default namespace has no namespace at all.
        _ if p.is_empty() => return Ok(local.to_string()),
        // Some files use a standard prefix without declaring it; read it as the standard one.
        _ => match uri_of(p) {
            Some(u) => u.to_string(),
            None => return Err(XmlError::UndeclaredPrefix(p.to_string())),
        },
    };
    let out = map.prefix_for(&uri, p);
    Ok(format!("{out}:{local}"))
}

/// Writes one XML part, declaring its namespaces on the root element.
pub fn write(doc: &XmlDocument) -> Vec<u8> {
    let mut out = String::with_capacity(4096);
    out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    // Every prefix the tree uses must be declared, even one added after reading.
    let mut decls: Vec<(String, String)> = doc.namespaces.clone();
    let mut used = Vec::new();
    collect_prefixes(&doc.root, &mut used);
    for p in used {
        if p == "xml" || decls.iter().any(|(q, _)| *q == p) {
            continue;
        }
        if let Some(u) = uri_of(&p) {
            decls.push((p, u.to_string()));
        }
    }
    write_element(&doc.root, Some(&decls), &mut out);
    out.into_bytes()
}

fn collect_prefixes(el: &Element, used: &mut Vec<String>) {
    let mut add = |name: &str| {
        if let Some((p, _)) = name.split_once(':')
            && !used.iter().any(|u| u == p)
        {
            used.push(p.to_string());
        }
    };
    add(&el.name);
    for (k, _) in &el.attrs {
        add(k);
    }
    for c in el.elements() {
        collect_prefixes(c, used);
    }
}

fn write_element(el: &Element, decls: Option<&[(String, String)]>, out: &mut String) {
    out.push('<');
    out.push_str(&el.name);
    if let Some(decls) = decls {
        for (p, u) in decls {
            out.push_str(" xmlns:");
            out.push_str(p);
            out.push_str("=\"");
            escape_attr(u, out);
            out.push('"');
        }
    }
    for (k, v) in &el.attrs {
        out.push(' ');
        out.push_str(k);
        out.push_str("=\"");
        escape_attr(v, out);
        out.push('"');
    }
    if el.children.is_empty() {
        out.push_str("/>");
        return;
    }
    out.push('>');
    for c in &el.children {
        match c {
            Node::Element(e) => write_element(e, None, out),
            Node::Text(t) => escape_text(t, out),
            Node::Comment(c) => {
                out.push_str("<!--");
                out.push_str(c);
                out.push_str("-->");
            }
            Node::Pi(p) => {
                out.push_str("<?");
                out.push_str(p);
                out.push_str("?>");
            }
        }
    }
    out.push_str("</");
    out.push_str(&el.name);
    out.push('>');
}

fn escape_text(s: &str, out: &mut String) {
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\r' => out.push_str("&#13;"),
            c => out.push(c),
        }
    }
}

fn escape_attr(s: &str, out: &mut String) {
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\t' => out.push_str("&#9;"),
            '\n' => out.push_str("&#10;"),
            '\r' => out.push_str("&#13;"),
            c => out.push(c),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn foreign_prefixes_become_the_usual_ones() {
        let src = r#"<?xml version="1.0"?>
<o:document-content xmlns:o="urn:oasis:names:tc:opendocument:xmlns:office:1.0"
  xmlns:t="urn:oasis:names:tc:opendocument:xmlns:text:1.0"
  xmlns:x="http://example.com/x"><o:body><t:p t:style-name="P1" x:keep="1">a &amp; b&#32;c</t:p></o:body></o:document-content>"#;
        let doc = parse(src.as_bytes()).unwrap();
        assert_eq!(doc.root.name, "office:document-content");
        let p = &doc.root.child("office:body").unwrap().child("text:p").unwrap();
        assert_eq!(p.attr("text:style-name"), Some("P1"));
        assert_eq!(p.attr("x:keep"), Some("1"));
        assert_eq!(p.text(), "a & b c");
        let again = parse(&write(&doc)).unwrap();
        assert_eq!(again, doc);
    }

    #[test]
    fn a_clashing_prefix_is_renamed() {
        let src = r#"<a:r xmlns:a="http://a" xmlns:text="http://not-odf"><text:x/></a:r>"#;
        let doc = parse(src.as_bytes()).unwrap();
        assert_eq!(doc.root.name, "a:r");
        assert_eq!(doc.root.elements().next().unwrap().name, "ns1:x");
        assert_eq!(parse(&write(&doc)).unwrap(), doc);
    }

    #[test]
    fn whitespace_and_line_ends_in_attributes_survive() {
        let mut doc = XmlDocument {
            namespaces: vec![],
            root: Element::new("text:p")
                .with_attr("text:x", "a\tb\nc\"d")
                .with_text("x\r\ny  z"),
        };
        doc.namespaces
            .push(("text".into(), uri_of("text").unwrap().into()));
        assert_eq!(parse(&write(&doc)).unwrap(), doc);
    }

    #[test]
    fn a_second_prefix_for_one_namespace_stays_declared() {
        // RDFa names prefixes inside values, so `bar` must survive even though `foo` came first.
        let src =
            r#"<r xmlns:foo="uri:"><p xmlns:bar="uri:" xmlns:foo="uri:" about="[bar:x]" foo:y="1"/></r>"#;
        let doc = parse(src.as_bytes()).unwrap();
        let out = String::from_utf8(write(&doc)).unwrap();
        assert!(out.contains(r#"xmlns:bar="uri:""#), "{out}");
        assert_eq!(parse(out.as_bytes()).unwrap(), doc);
    }
}
