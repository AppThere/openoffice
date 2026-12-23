//! The Writer document model: paragraphs, spans, lists, tables and sections, the styles that
//! format them, and the editing operations the UNO-style API offers.

pub mod bookmark_edit;
pub mod edit;
pub mod field_edit;
pub mod format;
pub mod model;
pub mod numbering;
pub mod styles;
pub mod table_edit;

pub use model::{Block, Inline, Paragraph, TextDocument};
