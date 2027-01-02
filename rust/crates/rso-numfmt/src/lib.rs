//! AOO number formats, ported from `main/svl/source/numbers`: format codes parsed as
//! `zforscan.cxx` reads them ([`scan`]), numbers, dates, times, fractions and text shown through
//! them as `zformat.cxx` does ([`format`]), and each locale's built-in formats with the
//! formatter's lookups from `zforlist.cxx` ([`formatter`]).

pub mod format;
pub mod formatter;
pub mod input;
pub mod keywords;
pub mod scan;
pub mod types;
