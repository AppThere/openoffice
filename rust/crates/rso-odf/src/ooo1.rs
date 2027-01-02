//! OpenOffice.org 1.x files (`.sxc`, `.sxw`…) brought up to ODF as they are read.
//!
//! A port of the parts of AOO's `main/xmloff/source/transform` (OOo2Oasis.cxx,
//! StyleOOoTContext.cxx, PropertyActionsOOo.cxx) that a spreadsheet uses: the old namespaces,
//! the single `style:properties` element split by property type, the renamed font, page and
//! value attributes, annotations' author and date, and formulas' namespace. Drawing shapes and
//! form controls get their new namespaces and otherwise stay as they were.

use rso_model_core::{Element, Node, XmlDocument};

/// OOo 1.x namespace URIs and the ODF prefix each became.
const OLD_NAMESPACES: &[(&str, &str)] = &[
    ("http://openoffice.org/2000/office", "office"),
    ("http://openoffice.org/2000/style", "style"),
    ("http://openoffice.org/2000/text", "text"),
    ("http://openoffice.org/2000/table", "table"),
    ("http://openoffice.org/2000/drawing", "draw"),
    ("http://www.w3.org/1999/XSL/Format", "fo"),
    ("http://openoffice.org/2000/datastyle", "number"),
    ("http://www.w3.org/2000/svg", "svg"),
    ("http://openoffice.org/2000/chart", "chart"),
    ("http://openoffice.org/2000/dr3d", "dr3d"),
    ("http://openoffice.org/2000/form", "form"),
    ("http://openoffice.org/2000/script", "script"),
    ("http://openoffice.org/2000/meta", "meta"),
    ("http://openoffice.org/2001/config", "config"),
];

/// Whether a part uses the OOo 1.x namespaces.
pub fn is_old(doc: &XmlDocument) -> bool {
    doc.namespaces
        .iter()
        .any(|(_, u)| OLD_NAMESPACES.iter().any(|(o, _)| o == u))
}

/// Brings one part up to ODF 1.2. `spreadsheet` puts the body's sheets into
/// `office:spreadsheet`, as a Calc file needs.
pub fn upgrade(doc: &mut XmlDocument, spreadsheet: bool) {
    let mut rename: Vec<(String, &'static str)> = Vec::new();
    // Each old binding becomes the new one in its place, so the part declares its namespaces in
    // the same order when it is written and read again.
    for (p, u) in &mut doc.namespaces {
        if let Some((_, new)) = OLD_NAMESPACES.iter().find(|(o, _)| o == u) {
            rename.push((p.clone(), new));
            *p = new.to_string();
            *u = crate::xml::uri_of(new).unwrap_or_default().to_string();
        }
    }
    rename_prefixes(&mut doc.root, &rename);
    let root = &mut doc.root;
    root.remove_attr("office:class");
    root.set_attr("office:version", "1.2");
    inch_to_in(root);
    upgrade_element(root);
    // Declare what the new elements use (`dc:creator` in notes), as a part read back would.
    let mut used = Vec::new();
    prefixes(&doc.root, &mut used);
    if uses_oooc(&doc.root) {
        used.push("oooc".into());
    }
    for p in used {
        if !doc.namespaces.iter().any(|(q, _)| *q == p)
            && let Some(u) = crate::xml::uri_of(&p)
        {
            doc.namespaces.push((p, u.to_string()));
        }
    }
    let root = &mut doc.root;
    if spreadsheet
        && let Some(body) = root.child_mut("office:body")
        && body.child("office:spreadsheet").is_none()
    {
        let children = std::mem::take(&mut body.children);
        body.children.push(Node::Element(Element {
            name: "office:spreadsheet".into(),
            attrs: Vec::new(),
            children,
        }));
    }
    // A 1.x sheet with no print ranges wasn't printed; in ODF it would print all of it
    // (OOo2Oasis.cxx, XMLTableOOoTransformerContext_Impl).
    if spreadsheet
        && let Some(sheets) = root
            .child_mut("office:body")
            .and_then(|b| b.child_mut("office:spreadsheet"))
    {
        for t in sheets.elements_mut().filter(|t| t.name == "table:table") {
            if t.attr("table:print-ranges").is_none() {
                t.set_attr("table:print", "false");
            }
        }
    }
}

/// 1.x wrote lengths in `inch`; ODF writes `in` (`XMLTransformerBase::ReplaceInchWithIn`, which
/// the transformer applies to every length property). Names, text and formulas keep theirs.
fn inch_to_in(e: &mut Element) {
    for (k, v) in &mut e.attrs {
        let local = k.split_once(':').map_or(k.as_str(), |(_, l)| l);
        let wordy = [
            "name",
            "formula",
            "condition",
            "string-value",
            "href",
            "title",
            "description",
        ]
        .iter()
        .any(|w| local.contains(w));
        if !wordy && let Some(fixed) = replace_inch(v) {
            *v = fixed;
        }
    }
    for c in e.elements_mut() {
        inch_to_in(c);
    }
}

/// `inch` after a digit or a point, in any case, becomes `in`; `None` when there is none.
fn replace_inch(v: &str) -> Option<String> {
    let b = v.as_bytes();
    let mut out = String::with_capacity(v.len());
    let (mut i, mut last, mut changed) = (1, 0, false);
    while i + 3 < b.len() {
        if (b[i - 1].is_ascii_digit() || b[i - 1] == b'.') && b[i..i + 4].eq_ignore_ascii_case(b"inch") {
            out.push_str(&v[last..i]);
            out.push_str("in");
            i += 4;
            last = i;
            changed = true;
        } else {
            i += 1;
        }
    }
    changed.then(|| out + &v[last..])
}

/// Whether a formula names the `oooc:` grammar, which the part must then declare.
fn uses_oooc(e: &Element) -> bool {
    e.attr("table:formula").is_some_and(|f| f.starts_with("oooc:")) || e.elements().any(uses_oooc)
}

fn prefixes(e: &Element, used: &mut Vec<String>) {
    let mut add = |name: &str| {
        if let Some((p, _)) = name.split_once(':')
            && p != "xml"
            && !used.iter().any(|u| u == p)
        {
            used.push(p.to_string());
        }
    };
    add(&e.name);
    for (k, _) in &e.attrs {
        add(k);
    }
    for c in e.elements() {
        prefixes(c, used);
    }
}

fn rename_prefixes(e: &mut Element, map: &[(String, &'static str)]) {
    let fix = |name: &mut String| {
        if let Some((p, local)) = name.split_once(':')
            && let Some((_, new)) = map.iter().find(|(old, _)| old == p)
            && p != *new
        {
            *name = format!("{new}:{local}");
        }
    };
    fix(&mut e.name);
    for (k, _) in &mut e.attrs {
        fix(k);
    }
    for c in e.elements_mut() {
        rename_prefixes(c, map);
    }
}

fn rename_attr(e: &mut Element, from: &str, to: &str) {
    if let Some((k, _)) = e.attrs.iter_mut().find(|(k, _)| k == from) {
        *k = to.to_string();
    }
}

fn upgrade_element(e: &mut Element) {
    match e.name.as_str() {
        "office:font-decls" => e.name = "office:font-face-decls".into(),
        "style:font-decl" => {
            e.name = "style:font-face".into();
            rename_attr(e, "fo:font-family", "svg:font-family");
            rename_attr(e, "style:font-style-name", "style:font-adornments");
        }
        "office:script" => e.name = "office:scripts".into(),
        "style:page-master" => e.name = "style:page-layout".into(),
        "style:master-page" => rename_attr(e, "style:page-master-name", "style:page-layout-name"),
        "table:table-cell" | "table:covered-table-cell" | "table:change-track-table-cell" => {
            for v in [
                "value-type",
                "value",
                "currency",
                "date-value",
                "time-value",
                "boolean-value",
                "string-value",
            ] {
                rename_attr(e, &format!("table:{v}"), &format!("office:{v}"));
            }
            rename_attr(e, "table:validation-name", "table:content-validation-name");
            if let Some((_, f)) = e.attrs.iter_mut().find(|(k, _)| k == "table:formula")
                && f.starts_with('=')
            {
                f.insert_str(0, "oooc:");
            }
        }
        "office:annotation" | "office:change-info" => {
            let mut front = Vec::new();
            for (attr, elem) in [
                ("office:author", "dc:creator"),
                ("office:chg-author", "dc:creator"),
                ("office:create-date", "dc:date"),
                ("office:chg-date-time", "dc:date"),
                ("office:create-date-string", "meta:date-string"),
            ] {
                if let Some(v) = e.remove_attr(attr) {
                    front.push(Node::Element(Element::new(elem).with_text(v)));
                }
            }
            e.children.splice(0..0, front);
        }
        _ => {}
    }
    if let Some((_, fam)) = e.attrs.iter_mut().find(|(k, _)| k == "style:family")
        && fam == "graphics"
    {
        *fam = "graphic".into();
    }
    if e.children
        .iter()
        .any(|n| n.as_element().is_some_and(|c| c.is("style:properties")))
    {
        split_properties(e);
    }
    for c in e.elements_mut() {
        upgrade_element(c);
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Graphic,
    DrawingPage,
    PageLayout,
    HeaderFooter,
    Text,
    Paragraph,
    Ruby,
    Section,
    Table,
    TableColumn,
    TableRow,
    TableCell,
    ListLevel,
    Chart,
}

impl Kind {
    fn element(self) -> &'static str {
        match self {
            Kind::Graphic => "style:graphic-properties",
            Kind::DrawingPage => "style:drawing-page-properties",
            Kind::PageLayout => "style:page-layout-properties",
            Kind::HeaderFooter => "style:header-footer-properties",
            Kind::Text => "style:text-properties",
            Kind::Paragraph => "style:paragraph-properties",
            Kind::Ruby => "style:ruby-properties",
            Kind::Section => "style:section-properties",
            Kind::Table => "style:table-properties",
            Kind::TableColumn => "style:table-column-properties",
            Kind::TableRow => "style:table-row-properties",
            Kind::TableCell => "style:table-cell-properties",
            Kind::ListLevel => "style:list-level-properties",
            Kind::Chart => "style:chart-properties",
        }
    }

    fn table(self) -> &'static [(&'static str, Action)] {
        match self {
            Kind::Graphic => GRAPHIC,
            Kind::DrawingPage => DRAWING_PAGE,
            Kind::PageLayout => PAGE_LAYOUT,
            Kind::HeaderFooter => HEADER_FOOTER,
            Kind::Text => TEXT,
            Kind::Paragraph => PARAGRAPH,
            Kind::Ruby => &[],
            Kind::Section => SECTION,
            Kind::Table => TABLE,
            Kind::TableColumn => TABLE_COLUMN,
            Kind::TableRow => TABLE_ROW,
            Kind::TableCell => TABLE_CELL,
            Kind::ListLevel => LIST_LEVEL,
            Kind::Chart => CHART,
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Action {
    Copy,
    Rename(&'static str),
    Remove,
    Duplicate(Kind),
    Underline,
    LineThrough,
    KeepWithNext,
    BreakInside,
    LineMode,
}

/// The property types a style's properties may go to, as `StyleOOoTContext.cxx` has them.
fn kinds_for(e: &Element) -> &'static [Kind] {
    use Kind::*;
    let family = e.attr("style:family").unwrap_or_default();
    match e.name.as_str() {
        "style:style" | "style:default-style" => match family {
            "graphic" | "graphics" | "presentation" => &[Graphic, Paragraph, Text],
            "drawing-page" => &[DrawingPage],
            "text" => &[Text],
            "paragraph" => &[Paragraph, Text],
            "ruby" => &[Ruby],
            "section" => &[Section],
            "table" => &[Table],
            "table-column" => &[TableColumn],
            "table-row" => &[TableRow],
            "table-cell" => &[TableCell, Paragraph, Text],
            "chart" => &[Chart, Graphic, Paragraph, Text],
            _ => &[Graphic, Paragraph, Text],
        },
        "style:page-master" | "style:page-layout" => &[PageLayout],
        "style:header-style" | "style:footer-style" => &[HeaderFooter],
        n if n.starts_with("text:list-level-style") => &[ListLevel],
        n if n.starts_with("number:") => &[Text],
        _ => &[Graphic, Paragraph, Text],
    }
}

fn split_properties(e: &mut Element) {
    let kinds = kinds_for(e);
    let mut out: Vec<(Kind, Element)> = kinds.iter().map(|k| (*k, Element::new(k.element()))).collect();
    let mut first_at = None;
    let mut children = Vec::new();
    for n in std::mem::take(&mut e.children) {
        match n {
            Node::Element(p) if p.is("style:properties") => {
                first_at.get_or_insert(children.len());
                for (k, v) in p.attrs {
                    place(&mut out, kinds, &k, v);
                }
                for c in p.children {
                    if let Node::Element(c) = c {
                        let target = match c.name.as_str() {
                            "style:tab-stops" | "style:drop-cap" if kinds.contains(&Kind::Paragraph) => {
                                Kind::Paragraph
                            }
                            _ => kinds[0],
                        };
                        let mut c = c;
                        upgrade_element(&mut c);
                        if let Some((_, el)) = out.iter_mut().find(|(k, _)| *k == target) {
                            el.children.push(Node::Element(c));
                        }
                    }
                }
            }
            other => children.push(other),
        }
    }
    let props: Vec<Node> = out
        .into_iter()
        .filter(|(_, el)| !el.attrs.is_empty() || !el.children.is_empty())
        .map(|(_, el)| Node::Element(el))
        .collect();
    let at = first_at.unwrap_or(0).min(children.len());
    children.splice(at..at, props);
    e.children = children;
}

fn place(out: &mut [(Kind, Element)], kinds: &[Kind], name: &str, value: String) {
    let found = kinds
        .iter()
        .find_map(|k| k.table().iter().find(|(n, _)| *n == name).map(|(_, a)| (*k, *a)));
    let (kind, action) = found.unwrap_or((kinds[0], Action::Copy));
    let mut put = |k: Kind, n: &str, v: &str| {
        if let Some((_, el)) = out.iter_mut().find(|(kk, _)| *kk == k) {
            el.set_attr(n, v);
        }
    };
    match action {
        Action::Copy => put(kind, name, &value),
        Action::Rename(to) => put(kind, to, &value),
        Action::Remove => {}
        Action::Duplicate(other) => {
            put(kind, name, &value);
            if kinds.contains(&other) {
                put(other, name, &value);
            }
        }
        Action::Underline => {
            let (style, double, bold) = match value.trim() {
                "single" => ("solid", false, false),
                "double" => ("solid", true, false),
                "bold" => ("solid", false, true),
                "bold-dotted" => ("dotted", false, true),
                "bold-dash" => ("dash", false, true),
                "bold-long-dash" => ("long-dash", false, true),
                "bold-dot-dash" => ("dot-dash", false, true),
                "bold-dot-dot-dash" => ("dot-dot-dash", false, true),
                "bold-wave" => ("wave", false, true),
                "double-wave" => ("wave", true, false),
                other => (other, false, false),
            };
            put(kind, "style:text-underline-style", style);
            if double {
                put(kind, "style:text-underline-type", "double");
            }
            if bold {
                put(kind, "style:text-underline-width", "bold");
            }
        }
        Action::LineThrough => {
            let (style, double, bold, text) = match value.trim() {
                "single-line" => ("solid", false, false, None),
                "double-line" => ("solid", true, false, None),
                "thick-line" => ("solid", false, true, None),
                "slash" => ("solid", false, false, Some("/")),
                "X" => ("solid", false, false, Some("X")),
                other => (other, false, false, None),
            };
            put(kind, "style:text-line-through-style", style);
            if double {
                put(kind, "style:text-line-through-type", "double");
            }
            if bold {
                put(kind, "style:text-line-through-width", "bold");
            }
            if let Some(t) = text {
                put(kind, "style:text-line-through-text", t);
            }
        }
        Action::LineMode => {
            let mode = if value.trim() == "true" {
                "continuous"
            } else {
                "skip-white-space"
            };
            put(kind, "style:text-underline-mode", mode);
            put(kind, "style:text-line-through-mode", mode);
        }
        Action::KeepWithNext => {
            put(kind, name, if value.trim() == "true" { "always" } else { "auto" });
        }
        Action::BreakInside => {
            put(
                kind,
                "fo:keep-together",
                if value.trim() == "avoid" { "always" } else { "auto" },
            );
        }
    }
}

// Generated from main/xmloff/source/transform/PropertyActionsOOo.cxx: for each property
// type, the OOo 1.x attributes it takes and what happens to each.

const GRAPHIC: &[(&str, Action)] = &[
    ("draw:stroke", Action::Copy),
    ("svg:stroke-width", Action::Copy),
    ("svg:stroke-color", Action::Copy),
    ("draw:marker-start-width", Action::Copy),
    ("draw:marker-end-width", Action::Copy),
    ("draw:marker-start-center", Action::Copy),
    ("draw:marker-end-center", Action::Copy),
    ("svg:stroke-opacity", Action::Copy),
    ("svg:stroke-linejoin", Action::Rename("draw:stroke-linejoin")),
    ("text:animation", Action::Copy),
    ("text:animation-direction", Action::Copy),
    ("text:animation-start-inside", Action::Copy),
    ("text:animation-stop-inside", Action::Copy),
    ("text:animation-repeat", Action::Copy),
    ("text:animation-delay", Action::Copy),
    ("text:animation-steps", Action::Copy),
    ("draw:auto-grow-width", Action::Rename("draw:auto-grow-height")),
    ("draw:auto-grow-height", Action::Rename("draw:auto-grow-width")),
    ("draw:fit-to-size", Action::Copy),
    ("draw:textarea-vertical-align", Action::Copy),
    ("draw:textarea-horizontal-align", Action::Copy),
    ("draw:color-mode", Action::Copy),
    ("draw:color-inversion", Action::Copy),
    ("draw:luminance", Action::Copy),
    ("draw:contrast", Action::Copy),
    ("draw:gamma", Action::Copy),
    ("draw:red", Action::Copy),
    ("draw:green", Action::Copy),
    ("draw:blue", Action::Copy),
    ("draw:shadow", Action::Copy),
    ("draw:shadow-offset-x", Action::Copy),
    ("draw:shadow-offset-y", Action::Copy),
    ("draw:shadow-color", Action::Copy),
    ("draw:shadow-transparency", Action::Rename("draw:shadow-opacity")),
    ("draw:start-line-spacing-horizontal", Action::Copy),
    ("draw:start-line-spacing-vertical", Action::Copy),
    ("draw:end-line-spacing-horizontal", Action::Copy),
    ("draw:end-line-spacing-vertical", Action::Copy),
    ("draw:line-distance", Action::Copy),
    ("draw:guide-overhang", Action::Copy),
    ("draw:guide-distance", Action::Copy),
    ("draw:start-guide", Action::Copy),
    ("draw:end-guide", Action::Copy),
    ("draw:placing", Action::Copy),
    ("draw:parallel", Action::Copy),
    ("draw:measure-align", Action::Copy),
    ("draw:measure-vertical-align", Action::Copy),
    ("draw:unit", Action::Copy),
    ("draw:show-unit", Action::Copy),
    ("draw:decimal-places", Action::Copy),
    ("draw:caption-type", Action::Copy),
    ("draw:caption-angle-type", Action::Copy),
    ("draw:caption-angle", Action::Copy),
    ("draw:caption-gap", Action::Copy),
    ("draw:caption-escape-direction", Action::Copy),
    ("draw:caption-escape", Action::Copy),
    ("draw:caption-line-length", Action::Copy),
    ("draw:caption-fit-line-length", Action::Copy),
    ("dr3d:horizontal-segments", Action::Copy),
    ("dr3d:vertical-segments", Action::Copy),
    ("dr3d:edge-rounding", Action::Copy),
    ("dr3d:edge-rounding-mode", Action::Copy),
    ("dr3d:back-scale", Action::Copy),
    ("dr3d:depth", Action::Copy),
    ("dr3d:backface-culling", Action::Copy),
    ("dr3d:lighting-mode", Action::Copy),
    ("dr3d:normals-kind", Action::Copy),
    ("dr3d:normals-direction", Action::Copy),
    ("dr3d:tex-generation-mode-x", Action::Copy),
    ("dr3d:tex-generation-mode-y", Action::Copy),
    ("dr3d:end-angle", Action::Copy),
    ("dr3d:tex-kind", Action::Copy),
    ("dr3d:tex-filter", Action::Copy),
    ("dr3d:tex-mode", Action::Copy),
    ("dr3d:ambient-color", Action::Copy),
    ("dr3d:emissive-color", Action::Copy),
    ("dr3d:specular-color", Action::Copy),
    ("dr3d:diffuse-color", Action::Copy),
    ("dr3d:shininess", Action::Copy),
    ("dr3d:shadow", Action::Copy),
    ("svg:width", Action::Copy),
    ("svg:height", Action::Copy),
    ("style:rel-width", Action::Copy),
    ("style:rel-height", Action::Copy),
    ("fo:min-height", Action::Copy),
    ("fo:min-width", Action::Copy),
    ("fo:max-height", Action::Copy),
    ("fo:max-width", Action::Copy),
    ("fo:margin-left", Action::Duplicate(Kind::Paragraph)),
    ("fo:margin-right", Action::Duplicate(Kind::Paragraph)),
    ("fo:margin-top", Action::Duplicate(Kind::Paragraph)),
    ("fo:margin-bottom", Action::Duplicate(Kind::Paragraph)),
    ("fo:background-color", Action::Copy),
    ("style:background-transparency", Action::Copy),
    ("fo:border", Action::Copy),
    ("fo:border-top", Action::Copy),
    ("fo:border-bottom", Action::Copy),
    ("fo:border-left", Action::Copy),
    ("fo:border-right", Action::Copy),
    ("style:border-line-width", Action::Copy),
    ("style:border-line-width-top", Action::Copy),
    ("style:border-line-width-bottom", Action::Copy),
    ("style:border-line-width-left", Action::Copy),
    ("style:border-line-width-right", Action::Copy),
    ("fo:padding", Action::Copy),
    ("fo:padding-top", Action::Copy),
    ("fo:padding-bottom", Action::Copy),
    ("fo:padding-left", Action::Copy),
    ("fo:padding-right", Action::Copy),
    ("style:shadow", Action::Copy),
    ("style:print-content", Action::Copy),
    ("style:protect", Action::Copy),
    ("style:horizontal-pos", Action::Copy),
    ("svg:x", Action::Copy),
    ("style:horizontal-rel", Action::Copy),
    ("style:vertical-pos", Action::Copy),
    ("svg:y", Action::Copy),
    ("style:vertical-rel", Action::Copy),
    ("text:anchor-type", Action::Copy),
    ("text:anchor-page-number", Action::Copy),
    ("style:editable", Action::Copy),
    ("style:wrap", Action::Copy),
    ("style:wrap-dynamic-treshold", Action::Copy),
    ("style:number-wrapped-paragraphs", Action::Copy),
    ("style:wrap-contour", Action::Copy),
    ("style:wrap-contour-mode", Action::Copy),
    ("style:run-through", Action::Copy),
    ("style:flow-with-text", Action::Copy),
    ("style:overflow-behavior", Action::Copy),
    ("style:mirror", Action::Copy),
    ("style:mirror", Action::Copy),
    ("fo:clip", Action::Copy),
    ("draw:frame-display-scrollbar", Action::Copy),
    ("draw:frame-display-border", Action::Copy),
    ("draw:frame-margin-horizontal", Action::Copy),
    ("draw:frame-margin-vertical", Action::Copy),
    ("draw:visible-area-left", Action::Copy),
    ("draw:visible-area-top", Action::Copy),
    ("draw:visible-area-width", Action::Copy),
    ("draw:visible-area-height", Action::Copy),
    ("draw:stroke-dash", Action::Copy),
    ("draw:marker-start", Action::Copy),
    ("draw:marker-end", Action::Copy),
    ("draw:fill", Action::Copy),
    ("draw:fill-color", Action::Copy),
    ("draw:fill-gradient-name", Action::Copy),
    ("draw:gradient-step-count", Action::Copy),
    ("draw:fill-hatch-name", Action::Copy),
    ("draw:fill-hatch-solid", Action::Copy),
    ("draw:fill-image-name", Action::Copy),
    ("style:repeat", Action::Copy),
    ("draw:fill-image-width", Action::Copy),
    ("draw:fill-image-height", Action::Copy),
    ("draw:fill-image-ref-point-x", Action::Copy),
    ("draw:fill-image-ref-point-y", Action::Copy),
    ("draw:fill-image-ref-point", Action::Copy),
    ("draw:tile-repeat-offset", Action::Copy),
    ("draw:transparency", Action::Copy),
    ("draw:transparency-name", Action::Rename("draw:opacity-name")),
    ("draw:move-protect", Action::Copy),
    ("draw:size-protect", Action::Copy),
    ("draw:fit-to-contour", Action::Copy),
    ("draw:fontwork-style", Action::Copy),
    ("draw:fontwork-adjust", Action::Copy),
    ("draw:fontwork-distance", Action::Copy),
    ("draw:fontwork-start", Action::Copy),
    ("draw:fontwork-mirror", Action::Copy),
    ("draw:fontwork-outline", Action::Copy),
    ("draw:fontwork-shadow", Action::Copy),
    ("draw:fontwork-shadow-color", Action::Copy),
    ("draw:fontwork-shadow-offset-x", Action::Copy),
    ("draw:fontwork-shadow-offset-y", Action::Copy),
    ("draw:fontwork-form", Action::Copy),
    ("draw:fontwork-hide-form", Action::Copy),
    ("draw:fontwork-shadow-transparence", Action::Copy),
    ("draw:wrap-influence-on-position", Action::Copy),
    ("draw:mirror", Action::Copy),
    ("style:writing-mode", Action::Copy),
];

const DRAWING_PAGE: &[(&str, Action)] = &[
    ("draw:fill-gradient-name", Action::Copy),
    ("draw:fill-hatch-name", Action::Copy),
    ("draw:fill-hatch-solid", Action::Copy),
    ("draw:fill-image-name", Action::Copy),
    ("draw:fill-image-width", Action::Copy),
    ("draw:fill-image-height", Action::Copy),
    ("draw:opacity-name", Action::Copy),
];

const PAGE_LAYOUT: &[(&str, Action)] = &[
    ("fo:page-width", Action::Copy),
    ("fo:page-height", Action::Copy),
    ("fo:margin-left", Action::Copy),
    ("fo:margin-right", Action::Copy),
    ("fo:margin-top", Action::Copy),
    ("fo:margin-bottom", Action::Copy),
    ("fo:border", Action::Copy),
    ("fo:border-top", Action::Copy),
    ("fo:border-bottom", Action::Copy),
    ("fo:border-left", Action::Copy),
    ("fo:border-right", Action::Copy),
    ("style:border-line-width", Action::Copy),
    ("style:border-line-width-top", Action::Copy),
    ("style:border-line-width-bottom", Action::Copy),
    ("style:border-line-width-left", Action::Copy),
    ("style:border-line-width-right", Action::Copy),
    ("fo:padding", Action::Copy),
    ("fo:padding-top", Action::Copy),
    ("fo:padding-bottom", Action::Copy),
    ("fo:padding-left", Action::Copy),
    ("fo:padding-right", Action::Copy),
    ("style:shadow", Action::Copy),
    ("style:footnote-max-height", Action::Copy),
    ("style:layout-grid-base-height", Action::Copy),
    ("style:layout-grid-ruby-height", Action::Copy),
    ("style:register-truth-ref-style-name", Action::Copy),
];

const HEADER_FOOTER: &[(&str, Action)] = &[
    ("svg:height", Action::Copy),
    ("fo:min-height", Action::Copy),
    ("fo:margin-left", Action::Copy),
    ("fo:margin-right", Action::Copy),
    ("fo:margin-top", Action::Copy),
    ("fo:margin-bottom", Action::Copy),
    ("fo:border", Action::Copy),
    ("fo:border-top", Action::Copy),
    ("fo:border-bottom", Action::Copy),
    ("fo:border-left", Action::Copy),
    ("fo:border-right", Action::Copy),
    ("style:border-line-width", Action::Copy),
    ("style:border-line-width-top", Action::Copy),
    ("style:border-line-width-bottom", Action::Copy),
    ("style:border-line-width-left", Action::Copy),
    ("style:border-line-width-right", Action::Copy),
    ("fo:padding", Action::Copy),
    ("fo:padding-top", Action::Copy),
    ("fo:padding-bottom", Action::Copy),
    ("fo:padding-left", Action::Copy),
    ("fo:padding-right", Action::Copy),
    ("style:shadow", Action::Copy),
];

const TEXT: &[(&str, Action)] = &[
    ("fo:font-variant", Action::Copy),
    ("fo:text-transform", Action::Copy),
    ("fo:color", Action::Copy),
    ("style:use-window-font-color", Action::Copy),
    ("style:text-outline", Action::Copy),
    ("style:text-crossing-out", Action::LineThrough),
    ("style:text-position", Action::Copy),
    ("style:font-name", Action::Copy),
    ("style:font-name-asian", Action::Copy),
    ("style:font-name-complex", Action::Copy),
    ("fo:font-family", Action::Copy),
    ("style:font-family-asian", Action::Copy),
    ("style:font-family-complex", Action::Copy),
    ("style:font-family-generic", Action::Copy),
    ("style:font-family-generic-asian", Action::Copy),
    ("style:font-family-generic-complex", Action::Copy),
    ("style:font-style-name", Action::Copy),
    ("style:font-style-name-asian", Action::Copy),
    ("style:font-style-name-complex", Action::Copy),
    ("style:font-pitch", Action::Copy),
    ("style:font-pitch-asian", Action::Copy),
    ("style:font-pitch-complex", Action::Copy),
    ("style:font-charset", Action::Copy),
    ("fo:font-size", Action::Copy),
    ("style:font-size-asian", Action::Copy),
    ("style:font-size-complex", Action::Copy),
    ("style:font-size-rel", Action::Copy),
    ("style:font-size-rel-asian", Action::Copy),
    ("style:font-size-rel-complex", Action::Copy),
    ("style:script-type", Action::Copy),
    ("fo:letter-spacing", Action::Copy),
    ("fo:language", Action::Copy),
    ("style:language-asian", Action::Copy),
    ("style:language-complex", Action::Copy),
    ("fo:country", Action::Copy),
    ("style:country-asian", Action::Copy),
    ("style:country-complex", Action::Copy),
    ("fo:font-style", Action::Copy),
    ("style:font-style-asian", Action::Copy),
    ("style:font-style-complex", Action::Copy),
    ("style:font-relief", Action::Copy),
    ("fo:text-shadow", Action::Copy),
    ("style:text-underline", Action::Underline),
    ("style:text-underline-color", Action::Copy),
    ("fo:font-weight", Action::Copy),
    ("style:font-weight-asian", Action::Copy),
    ("style:font-weight-complex", Action::Copy),
    ("fo:score-spaces", Action::LineMode),
    ("style:letter-kerning", Action::Copy),
    ("style:text-blinking", Action::Copy),
    (
        "style:text-background-color",
        Action::Rename("fo:background-color"),
    ),
    ("style:text-combine", Action::Copy),
    ("style:text-combine-start-char", Action::Copy),
    ("style:text-combine-end-char", Action::Copy),
    ("style:text-emphasize", Action::Copy),
    ("style:text-scale", Action::Copy),
    ("style:text-rotation-angle", Action::Copy),
    ("style:text-rotation-scale", Action::Copy),
    ("text:display", Action::Copy),
    ("fo:hyphenate", Action::Copy),
    ("fo:hyphenation-remain-char-count", Action::Copy),
    ("fo:hyphenation-push-char-count", Action::Copy),
    ("style:text-overline-style", Action::Remove),
    ("style:text-overline-color", Action::Remove),
    ("fo:wrap-option", Action::Remove),
];

const PARAGRAPH: &[(&str, Action)] = &[
    ("fo:line-height", Action::Copy),
    ("style:line-height-at-least", Action::Copy),
    ("style:line-spacing", Action::Copy),
    ("fo:text-align", Action::Copy),
    ("fo:text-align-last", Action::Copy),
    ("style:text-align", Action::Rename("fo:text-align")),
    ("style:justify-single-word", Action::Copy),
    ("style:break-inside", Action::BreakInside),
    ("fo:widows", Action::Copy),
    ("fo:orphans", Action::Copy),
    ("style:tab-stop-distance", Action::Copy),
    ("fo:hyphenation-keep", Action::Copy),
    ("fo:hyphenation-ladder-count", Action::Copy),
    ("style:register-true", Action::Copy),
    ("fo:margin-left", Action::Copy),
    ("fo:margin-right", Action::Copy),
    ("fo:text-indent", Action::Copy),
    ("style:auto-text-indent", Action::Copy),
    ("fo:margin-top", Action::Copy),
    ("fo:margin-bottom", Action::Copy),
    ("fo:break-before", Action::Copy),
    ("fo:break-after", Action::Copy),
    ("fo:background-color", Action::Copy),
    ("fo:border", Action::Copy),
    ("fo:border-top", Action::Copy),
    ("fo:border-bottom", Action::Copy),
    ("fo:border-left", Action::Copy),
    ("fo:border-right", Action::Copy),
    ("style:border-line-width", Action::Copy),
    ("style:border-line-width-top", Action::Copy),
    ("style:border-line-width-bottom", Action::Copy),
    ("style:border-line-width-left", Action::Copy),
    ("style:border-line-width-right", Action::Copy),
    ("fo:padding", Action::Copy),
    ("fo:padding-top", Action::Copy),
    ("fo:padding-bottom", Action::Copy),
    ("fo:padding-left", Action::Copy),
    ("fo:padding-right", Action::Copy),
    ("style:shadow", Action::Copy),
    ("fo:keep-with-next", Action::KeepWithNext),
    ("text:number-lines", Action::Copy),
    ("text:line-number", Action::Copy),
    ("style:vertical-align", Action::Copy),
    ("style:writing-mode", Action::Copy),
    ("draw:writing-mode", Action::Rename("style:writing-mode")),
    ("style:writing-mode-automatic", Action::Copy),
    ("style:snap-to-layout-grid", Action::Copy),
    ("style:page-number", Action::Copy),
    ("style:background-transparency", Action::Copy),
    ("style:text-autospace", Action::Copy),
    ("style:punctuation-wrap", Action::Copy),
    ("style:line-break", Action::Copy),
    ("text:enable-numbering", Action::Copy),
    ("style:font-independent-line-spacing", Action::Copy),
    ("style:default-outline-level", Action::Remove),
];

const SECTION: &[(&str, Action)] = &[
    ("fo:margin-left", Action::Copy),
    ("fo:margin-right", Action::Copy),
];

const TABLE: &[(&str, Action)] = &[
    ("style:width", Action::Copy),
    ("fo:margin-left", Action::Copy),
    ("fo:margin-right", Action::Copy),
    ("fo:margin-top", Action::Copy),
    ("fo:margin-bottom", Action::Copy),
    ("fo:keep-with-next", Action::KeepWithNext),
];

const TABLE_COLUMN: &[(&str, Action)] = &[("style:column-width", Action::Copy)];

const TABLE_ROW: &[(&str, Action)] = &[
    ("style:row-height", Action::Copy),
    ("style:min-row-height", Action::Copy),
];

const TABLE_CELL: &[(&str, Action)] = &[
    ("fo:vertical-align", Action::Rename("style:vertical-align")),
    ("fo:text-align", Action::Duplicate(Kind::Paragraph)),
    ("style:text-align-source", Action::Copy),
    ("fo:direction", Action::Rename("style:direction")),
    ("style:glyph-orientation-vertical", Action::Copy),
    ("style:shadow", Action::Copy),
    ("fo:background-color", Action::Copy),
    ("fo:border", Action::Copy),
    ("fo:border-top", Action::Copy),
    ("fo:border-bottom", Action::Copy),
    ("fo:border-left", Action::Copy),
    ("fo:border-right", Action::Copy),
    ("style:border-line-width", Action::Copy),
    ("style:border-line-width-top", Action::Copy),
    ("style:border-line-width-bottom", Action::Copy),
    ("style:border-line-width-left", Action::Copy),
    ("style:border-line-width-right", Action::Copy),
    ("style:diagonal-bl-tr", Action::Copy),
    ("style:diagonal-bl-tr-width", Action::Copy),
    ("style:diagonal-tl-br", Action::Copy),
    ("style:diagonal-tl-br-width", Action::Copy),
    ("fo:padding", Action::Copy),
    ("fo:padding-top", Action::Copy),
    ("fo:padding-bottom", Action::Copy),
    ("fo:padding-left", Action::Copy),
    ("fo:padding-right", Action::Copy),
    ("fo:wrap-option", Action::Copy),
    ("style:repeat-content", Action::Copy),
    ("style:rotation-angle", Action::Copy),
    ("style:rotation-align", Action::Copy),
    ("style:cell-protect", Action::Copy),
    ("style:print-content", Action::Copy),
    ("style:decimal-places", Action::Copy),
];

const LIST_LEVEL: &[(&str, Action)] = &[
    ("text:space-before", Action::Copy),
    ("text:min-label-width", Action::Copy),
    ("text:min-label-distance", Action::Copy),
    ("fo:width", Action::Copy),
    ("fo:height", Action::Copy),
];

const CHART: &[(&str, Action)] = &[
    ("chart:scale-text", Action::Copy),
    ("chart:three-dimensional", Action::Copy),
    ("chart:deep", Action::Copy),
    ("chart:symbol-type", Action::Copy),
    ("chart:symbol-type", Action::Copy),
    ("chart:symbol-type", Action::Copy),
    ("chart:symbol-name", Action::Copy),
    ("chart:symbol-type", Action::Copy),
    ("xlink:href", Action::Copy),
    ("chart:symbol-width", Action::Copy),
    ("chart:symbol-height", Action::Copy),
    ("chart:vertical", Action::Copy),
    ("chart:connect-bars", Action::Copy),
    ("chart:gap-width", Action::Copy),
    ("chart:overlap", Action::Copy),
    ("chart:japanese-candle-stick", Action::Copy),
    ("chart:interpolation", Action::Copy),
    ("chart:spline-order", Action::Copy),
    ("chart:spline-resolution", Action::Copy),
    ("chart:pie-offset", Action::Copy),
    ("chart:lines", Action::Copy),
    ("chart:solid-type", Action::Copy),
    ("chart:stacked", Action::Copy),
    ("chart:percentage", Action::Copy),
    ("chart:link-data-style-to-source", Action::Copy),
    ("chart:visible", Action::Copy),
    ("chart:logarithmic", Action::Copy),
    ("chart:maximum", Action::Copy),
    ("chart:minimum", Action::Copy),
    ("chart:origin", Action::Copy),
    ("chart:tick-marks-major-inner", Action::Copy),
    ("chart:tick-marks-major-outer", Action::Copy),
    ("chart:tick-marks-minor-inner", Action::Copy),
    ("chart:tick-marks-minor-outer", Action::Copy),
    ("chart:display-label", Action::Copy),
    ("chart:text-overlap", Action::Copy),
    ("text:line-break", Action::Copy),
    ("chart:label-arrangement", Action::Copy),
    ("style:direction", Action::Copy),
    ("style:rotation-angle", Action::Copy),
    ("chart:data-label-number", Action::Copy),
    ("chart:data-label-text", Action::Copy),
    ("chart:data-label-symbol", Action::Copy),
    ("chart:mean-value", Action::Copy),
    ("chart:error-category", Action::Copy),
    ("chart:error-percentage", Action::Copy),
    ("chart:error-margin", Action::Copy),
    ("chart:error-lower-limit", Action::Copy),
    ("chart:error-upper-limit", Action::Copy),
    ("chart:error-upper-indicator", Action::Copy),
    ("chart:error-lower-indicator", Action::Copy),
    ("chart:series-source", Action::Copy),
    ("chart:regression-type", Action::Copy),
    ("fo:direction", Action::Rename("style:direction")),
    ("chart:splines", Action::Copy),
    ("text:rotation-angle", Action::Rename("style:rotation-angle")),
    ("chart:interval-major", Action::Copy),
    ("chart:interval-minor", Action::Copy),
    (
        "chart:stock-updown-bars",
        Action::Rename("chart:japanese-candle-stick"),
    ),
    ("chart:symbol", Action::Copy),
    ("chart:symbol-image-name", Action::Copy),
    ("chart:lines-used", Action::Copy),
    ("chart:stock-with-volume", Action::Copy),
];

#[cfg(test)]
mod inch_tests {
    #[test]
    fn inch_becomes_in() {
        assert_eq!(
            super::replace_inch("0.0346inch solid #000000").as_deref(),
            Some("0.0346in solid #000000")
        );
        assert_eq!(super::replace_inch("1.5INCH 2inch").as_deref(), Some("1.5in 2in"));
        assert_eq!(super::replace_inch("0.5cm"), None);
        assert_eq!(super::replace_inch("pinch"), None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xml;

    #[test]
    fn an_old_cell_style_and_cell_come_up_to_odf() {
        let old = r##"<office:document-content xmlns:office="http://openoffice.org/2000/office" xmlns:style="http://openoffice.org/2000/style" xmlns:table="http://openoffice.org/2000/table" xmlns:text="http://openoffice.org/2000/text" xmlns:fo="http://www.w3.org/1999/XSL/Format" office:class="spreadsheet" office:version="1.0"><office:font-decls><style:font-decl style:name="Albany" fo:font-family="Albany"/></office:font-decls><office:automatic-styles><style:style style:name="ce1" style:family="table-cell"><style:properties fo:background-color="#ff0000" fo:text-align="center" fo:font-size="16pt" style:text-underline="double"/></style:style></office:automatic-styles><office:body><table:table table:name="S"><table:table-row><table:table-cell table:value-type="float" table:value="3" table:formula="=[.A1]+1"><office:annotation office:author="Kim"><text:p>note</text:p></office:annotation><text:p>3</text:p></table:table-cell></table:table-row></table:table></office:body></office:document-content>"##;
        let mut doc = xml::parse(old.as_bytes()).unwrap();
        assert!(is_old(&doc));
        upgrade(&mut doc, true);
        let out = String::from_utf8(xml::write(&doc)).unwrap();
        for want in [
            r##"xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0""##,
            r##"<style:font-face style:name="Albany" svg:font-family="Albany"/>"##,
            r##"<style:table-cell-properties fo:background-color="#ff0000" fo:text-align="center"/><style:paragraph-properties fo:text-align="center"/><style:text-properties fo:font-size="16pt" style:text-underline-style="solid" style:text-underline-type="double"/>"##,
            r##"<office:spreadsheet><table:table"##,
            r##"office:value-type="float" office:value="3" table:formula="oooc:=[.A1]+1""##,
            r##"<office:annotation><dc:creator>Kim</dc:creator><text:p>note</text:p>"##,
        ] {
            assert!(out.contains(want), "missing {want}\nin {out}");
        }
        assert!(!out.contains("office:class"));
    }
}
