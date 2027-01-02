//! AOO number format codes: parsing, formatting and the built-in format table.
//!
//! So far: the General (“Standard”) format for numbers, [`general`], which a cell shows when no
//! format applies. Milestone 2 ports the rest of `main/svl/source/numbers`.

pub mod format;
pub mod formatter;
pub mod keywords;
pub mod scan;
pub mod types;

/// A number as AOO's General format shows it: up to 15 significant digits, trailing zeros
/// dropped, and scientific notation (`1.5E+20`) for very large or very small magnitudes.
/// Follows `SvNumberformat::ImpGetOutputStandard` and `rtl::math::doubleToUString` with
/// `rtl_math_StringFormat_Automatic`.
pub fn general(v: f64) -> String {
    if v.is_nan() {
        return "Err:502".into();
    }
    if v.is_infinite() {
        return "#NUM!".into();
    }
    if v == 0.0 {
        return "0".into();
    }
    let a = v.abs();
    if !(1e-5..1e15).contains(&a) {
        return scientific(v);
    }
    // Round to 15 significant digits.
    let digits = 15 - (a.log10().floor() as i32 + 1);
    let s = if digits > 0 {
        format!("{:.*}", digits as usize, v)
    } else {
        format!("{:.0}", v)
    };
    trim(&s)
}

fn trim(s: &str) -> String {
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        s.to_string()
    }
}

fn scientific(v: f64) -> String {
    let s = format!("{:.14e}", v);
    let (mant, exp) = s.split_once('e').expect("formatted with e");
    let exp: i32 = exp.parse().expect("exponent");
    let sign = if exp < 0 { '-' } else { '+' };
    format!("{}E{}{:02}", trim(mant), sign, exp.abs())
}

#[cfg(test)]
mod tests {
    use super::general;

    #[test]
    fn general_format() {
        assert_eq!(general(12.0), "12");
        assert_eq!(general(13.42), "13.42");
        assert_eq!(general(-0.2343123), "-0.2343123");
        assert_eq!(general(1.0 / 3.0), "0.333333333333333");
        assert_eq!(general(0.1 + 0.2), "0.3");
        assert_eq!(general(1.5e20), "1.5E+20");
        assert_eq!(general(2.5e-7), "2.5E-07");
    }
}
