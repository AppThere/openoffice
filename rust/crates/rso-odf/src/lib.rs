//! ODF XML: reading and writing parts as element trees, and Writer documents to and from the
//! text model. Unknown elements and attributes are kept and written back.

pub mod xml;

pub use xml::{XmlError, parse, write};
pub mod numfmt;
pub mod ooo1;
pub mod sheet;
pub use sheet::{OdsDocument, OdsError};
pub mod text;

pub use text::{OdtDocument, OdtError};
