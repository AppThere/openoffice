//! Calc's quick check for a plain number typed into a cell, before the full input
//! recognition of the number formatter. Ported from `main/sc/source/core/tool/stringutil.cxx`.

use rso_base::math::{ConversionStatus, string_to_double};

/// `ScStringUtil::parseSimpleNumber`: reads `s` as a number with an optional leading sign,
/// `dsep` as the decimal separator and `gsep` as a thousands separator that has to sit between
/// groups of exactly three digits before the decimal separator. `None` when `s` is anything
/// else.
pub fn parse_simple_number(s: &str, dsep: char, gsep: char) -> Option<f64> {
    // A non-breaking space counts as a plain one.
    let nbsp = |c: char| if c == '\u{A0}' { ' ' } else { c };
    let gsep = nbsp(gsep);
    let mut buf: Vec<char> = Vec::new();
    let mut pos_dsep: Option<usize> = None;
    let mut pos_gsep: Option<usize> = None;
    let mut digits = 0u32;
    let mut seen_digit = false;
    for (i, c) in s.chars().map(nbsp).enumerate() {
        if c.is_ascii_digit() {
            buf.push(c);
            seen_digit = true;
            digits += 1;
        } else if c == dsep {
            if pos_dsep.is_some() {
                return None;
            }
            if pos_gsep.is_some_and(|g| i - g != 4) {
                return None;
            }
            pos_dsep = Some(i);
            pos_gsep = None;
            buf.push(c);
            digits = 0;
        } else if c == gsep {
            if !seen_digit || pos_dsep.is_some() || (pos_gsep.is_some() && digits != 3) {
                return None;
            }
            pos_gsep = Some(i);
            digits = 0;
        } else if c == '-' || c == '+' {
            if i != 0 {
                return None;
            }
            buf.push(c);
        } else {
            return None;
        }
    }
    if pos_gsep.is_some() && digits != 3 {
        return None;
    }
    match string_to_double(&buf, dsep, gsep) {
        (v, ConversionStatus::Ok, _) => Some(v),
        _ => None,
    }
}
