//! Locale data, collation, segmentation, calendars and number formatting glue over ICU4X.
//!
//! So far: AOO's locale data ([`localedata`]), native digits ([`natnum`]) and the calendar
//! arithmetic that number formats need ([`calendar`]).

pub mod calendar;
pub mod localedata;
pub mod natnum;
