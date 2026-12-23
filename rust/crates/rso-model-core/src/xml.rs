//! An XML element tree that keeps everything it was given.
//!
//! Document models keep the parts of a file they don't understand as [`Element`]s, so those parts
//! are written back as they came. Names are qualified with the usual ODF prefix for their
//! namespace (`text:p`, `fo:color`), whatever prefix the file used; see `rso-odf`'s reader.

/// One XML element: its qualified name, attributes in their original order, and children.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Element {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub children: Vec<Node>,
}

/// A child of an element.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Node {
    Element(Element),
    Text(String),
    Comment(String),
    /// A processing instruction: target and content.
    Pi(String),
}

impl Node {
    pub fn as_element(&self) -> Option<&Element> {
        match self {
            Node::Element(e) => Some(e),
            _ => None,
        }
    }

    pub fn as_element_mut(&mut self) -> Option<&mut Element> {
        match self {
            Node::Element(e) => Some(e),
            _ => None,
        }
    }
}

impl From<Element> for Node {
    fn from(e: Element) -> Self {
        Node::Element(e)
    }
}

impl Element {
    pub fn new(name: impl Into<String>) -> Self {
        Element {
            name: name.into(),
            ..Default::default()
        }
    }

    /// Builder: adds an attribute.
    pub fn with_attr(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.set_attr(name, value);
        self
    }

    /// Builder: adds a child.
    pub fn with_child(mut self, child: impl Into<Node>) -> Self {
        self.children.push(child.into());
        self
    }

    /// Builder: adds a text child.
    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        self.children.push(Node::Text(text.into()));
        self
    }

    pub fn is(&self, name: &str) -> bool {
        self.name == name
    }

    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    /// Sets an attribute, keeping its place if it already exists.
    pub fn set_attr(&mut self, name: impl Into<String>, value: impl Into<String>) {
        let name = name.into();
        let value = value.into();
        if let Some(slot) = self.attrs.iter_mut().find(|(k, _)| *k == name) {
            slot.1 = value;
        } else {
            self.attrs.push((name, value));
        }
    }

    pub fn remove_attr(&mut self, name: &str) -> Option<String> {
        let i = self.attrs.iter().position(|(k, _)| k == name)?;
        Some(self.attrs.remove(i).1)
    }

    pub fn elements(&self) -> impl Iterator<Item = &Element> {
        self.children.iter().filter_map(Node::as_element)
    }

    pub fn elements_mut(&mut self) -> impl Iterator<Item = &mut Element> {
        self.children.iter_mut().filter_map(Node::as_element_mut)
    }

    pub fn child(&self, name: &str) -> Option<&Element> {
        self.elements().find(|e| e.name == name)
    }

    pub fn child_mut(&mut self, name: &str) -> Option<&mut Element> {
        self.elements_mut().find(|e| e.name == name)
    }

    /// The child with this name, created at the end if missing.
    pub fn child_or_insert(&mut self, name: &str) -> &mut Element {
        let i = match self
            .children
            .iter()
            .position(|n| matches!(n, Node::Element(e) if e.name == name))
        {
            Some(i) => i,
            None => {
                self.children.push(Node::Element(Element::new(name)));
                self.children.len() - 1
            }
        };
        self.children[i].as_element_mut().expect("just found or made")
    }

    /// Every descendant element, depth first, in document order.
    pub fn descendants(&self) -> Vec<&Element> {
        let mut out = Vec::new();
        fn walk<'a>(e: &'a Element, out: &mut Vec<&'a Element>) {
            for c in e.elements() {
                out.push(c);
                walk(c, out);
            }
        }
        walk(self, &mut out);
        out
    }

    /// The text of every descendant text node, joined.
    pub fn text(&self) -> String {
        let mut s = String::new();
        fn walk(e: &Element, s: &mut String) {
            for c in &e.children {
                match c {
                    Node::Text(t) => s.push_str(t),
                    Node::Element(e) => walk(e, s),
                    _ => {}
                }
            }
        }
        walk(self, &mut s);
        s
    }
}

/// A whole XML part: the namespace bindings beyond the standard ODF ones, and the root element.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct XmlDocument {
    /// `(prefix, namespace URI)` pairs the file bound that aren't in the standard table.
    pub namespaces: Vec<(String, String)>,
    pub root: Element,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attributes_keep_their_order_and_place() {
        let mut e = Element::new("text:p")
            .with_attr("text:style-name", "P1")
            .with_attr("xml:id", "x");
        e.set_attr("text:style-name", "P2");
        e.set_attr("text:class-names", "a");
        let names: Vec<_> = e.attrs.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(names, ["text:style-name", "xml:id", "text:class-names"]);
        assert_eq!(e.attr("text:style-name"), Some("P2"));
        assert_eq!(e.remove_attr("xml:id").as_deref(), Some("x"));
        assert_eq!(e.attr("xml:id"), None);
    }

    #[test]
    fn text_joins_descendants() {
        let e = Element::new("text:p")
            .with_text("a")
            .with_child(Element::new("text:span").with_text("b"))
            .with_text("c");
        assert_eq!(e.text(), "abc");
    }
}
