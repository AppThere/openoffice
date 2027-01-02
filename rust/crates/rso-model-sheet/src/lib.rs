//! The Calc document model: sheets, cells, ranges, names and its editing operations.
//!
//! A [`SpreadsheetDocument`] holds [`Sheet`]s of [`Cell`]s. Rows, columns and cells are kept as
//! the repeated runs ODF writes ([`runs`]), so a sheet of a million rows costs what its content
//! costs. Everything the model doesn't interpret stays as it was read, in cells' attributes, in
//! `content.xml` around the sheets, and in `styles.xml`.

pub mod address;
pub mod cell;
pub mod document;
pub mod props;
pub mod runs;
pub mod sheet;
pub mod stringutil;

pub use address::{CellAddr, MAX_COL, MAX_ROW, Range, column_name};
pub use cell::{Cell, CellValue};
pub use document::{SheetError, SpreadsheetDocument};
pub use sheet::{Sheet, Shift, flags};
