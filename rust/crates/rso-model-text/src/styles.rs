//! Finding styles: automatic styles in `content.xml`, then named and automatic styles in
//! `styles.xml`, following each style's parents.

use rso_model_core::Element;

use crate::model::TextDocument;

/// The `office:automatic-styles` element of `content.xml`.
pub fn content_auto(doc: &TextDocument) -> Option<&Element> {
    doc.content.root.child("office:automatic-styles")
}

/// The `office:styles` element of `styles.xml`.
pub fn named(doc: &TextDocument) -> Option<&Element> {
    doc.styles.root.child("office:styles")
}

/// The `office:automatic-styles` element of `styles.xml` (page layouts and the styles headers
/// and footers use).
pub fn styles_auto(doc: &TextDocument) -> Option<&Element> {
    doc.styles.root.child("office:automatic-styles")
}

fn find_in<'a>(
    container: Option<&'a Element>,
    element: &str,
    family: Option<&str>,
    name: &str,
) -> Option<&'a Element> {
    container?.elements().find(|e| {
        e.name == element
            && e.attr("style:name") == Some(name)
            && family.is_none_or(|f| e.attr("style:family") == Some(f))
    })
}

/// A `style:style` of `family` by name: automatic styles of the body first, then named styles.
pub fn style<'a>(doc: &'a TextDocument, family: &str, name: &str) -> Option<&'a Element> {
    find_in(content_auto(doc), "style:style", Some(family), name)
        .or_else(|| find_in(named(doc), "style:style", Some(family), name))
        .or_else(|| find_in(styles_auto(doc), "style:style", Some(family), name))
}

/// Whether `name` is an automatic style of the body.
pub fn is_automatic(doc: &TextDocument, family: &str, name: &str) -> bool {
    find_in(content_auto(doc), "style:style", Some(family), name).is_some()
}

/// The `style:default-style` for a family.
pub fn default_style<'a>(doc: &'a TextDocument, family: &str) -> Option<&'a Element> {
    named(doc)?
        .elements()
        .find(|e| e.name == "style:default-style" && e.attr("style:family") == Some(family))
}

/// A style and its parents, nearest first (cycles are cut), then the family's default style.
pub fn chain<'a>(doc: &'a TextDocument, family: &str, name: Option<&str>) -> Vec<&'a Element> {
    let mut out: Vec<&Element> = Vec::new();
    let mut next = name.map(str::to_string);
    while let Some(n) = next {
        let Some(s) = style(doc, family, &n) else { break };
        if out.iter().any(|o| std::ptr::eq(*o, s)) {
            break;
        }
        out.push(s);
        next = s.attr("style:parent-style-name").map(str::to_string);
    }
    out.extend(default_style(doc, family));
    out
}

/// A `text:list-style` by name.
pub fn list_style<'a>(doc: &'a TextDocument, name: &str) -> Option<&'a Element> {
    find_in(content_auto(doc), "text:list-style", None, name)
        .or_else(|| find_in(named(doc), "text:list-style", None, name))
        .or_else(|| find_in(styles_auto(doc), "text:list-style", None, name))
}

/// The document's outline numbering, `text:outline-style`.
pub fn outline_style(doc: &TextDocument) -> Option<&Element> {
    named(doc)?.child("text:outline-style")
}

/// The level style for `level` (1-based) in a list or outline style.
pub fn level_style(list: &Element, level: usize) -> Option<&Element> {
    list.elements()
        .find(|e| e.attr("text:level").and_then(|l| l.parse::<usize>().ok()) == Some(level))
}

/// The list style a paragraph style names, looking through its parents. An empty name stops
/// the search: it means "no list".
pub fn paragraph_list_style<'a>(doc: &'a TextDocument, style_name: Option<&str>) -> Option<&'a str> {
    for s in chain(doc, "paragraph", style_name) {
        if let Some(l) = s.attr("style:list-style-name") {
            return if l.is_empty() { None } else { Some(l) };
        }
    }
    None
}

/// A `style:font-face` declaration's family by its name, from either part.
pub fn font_family<'a>(doc: &'a TextDocument, name: &str) -> Option<&'a str> {
    for root in [&doc.content.root, &doc.styles.root] {
        if let Some(decls) = root.child("office:font-face-decls")
            && let Some(f) = decls
                .elements()
                .find(|e| e.is("style:font-face") && e.attr("style:name") == Some(name))
        {
            return f.attr("svg:font-family");
        }
    }
    None
}
