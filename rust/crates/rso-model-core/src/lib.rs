//! Styles, property sets, the undo journal, change tracking and fields shared by every document model.
//!
//! So far: the XML tree models keep unknown content in ([`xml`]), property values ([`value`]),
//! ODF units ([`units`]) and AOO's named properties over ODF style elements ([`props`]).

pub mod props;
pub mod units;
pub mod value;
pub mod xml;

pub use value::Value;
pub use xml::{Element, Node, XmlDocument};
