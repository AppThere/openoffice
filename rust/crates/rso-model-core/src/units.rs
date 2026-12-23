//! ODF lengths, colours and percentages as text, and back.
//!
//! Replaces the measure parts of `xmloff/source/style/xmluconv.cxx`.

/// Parses an ODF length (`0.5cm`, `3mm`, `1in`, `12pt`, `1pc`, `10px`) into 1/100 mm.
pub fn parse_length(s: &str) -> Option<i64> {
    let s = s.trim();
    let split = s
        .find(|c: char| c.is_ascii_alphabetic() || c == '%')
        .unwrap_or(s.len());
    let (num, unit) = s.split_at(split);
    let v: f64 = num.trim().parse().ok()?;
    let mm100 = match unit.trim() {
        "cm" => v * 1000.0,
        "mm" => v * 100.0,
        "in" | "inch" => v * 2540.0,
        "pt" => v * 2540.0 / 72.0,
        "pc" => v * 2540.0 / 6.0,
        "px" => v * 2540.0 / 96.0,
        "" => v,
        _ => return None,
    };
    Some(mm100.round() as i64)
}

/// Writes a length given in 1/100 mm as centimetres, exactly.
pub fn format_length(mm100: i64) -> String {
    let neg = mm100 < 0;
    let a = mm100.unsigned_abs();
    let (int, frac) = (a / 1000, a % 1000);
    let mut s = if neg { String::from("-") } else { String::new() };
    s.push_str(&int.to_string());
    if frac != 0 {
        let f = format!("{frac:03}");
        s.push('.');
        s.push_str(f.trim_end_matches('0'));
    }
    s.push_str("cm");
    s
}

/// Parses a font size or other measure into points.
pub fn parse_points(s: &str) -> Option<f64> {
    let s = s.trim();
    if let Some(n) = s.strip_suffix("pt") {
        return n.trim().parse().ok();
    }
    parse_length(s).map(|mm100| mm100 as f64 * 72.0 / 2540.0)
}

/// Writes points as `12pt` or `10.5pt`.
pub fn format_points(pt: f64) -> String {
    let r = (pt * 100.0).round() / 100.0;
    if r.fract() == 0.0 {
        format!("{}pt", r as i64)
    } else {
        let s = format!("{r:.2}");
        format!("{}pt", s.trim_end_matches('0').trim_end_matches('.'))
    }
}

/// Parses `#rrggbb` into `0xRRGGBB`.
pub fn parse_color(s: &str) -> Option<i64> {
    let h = s.trim().strip_prefix('#')?;
    if h.len() != 6 {
        return None;
    }
    i64::from_str_radix(h, 16).ok()
}

pub fn format_color(c: i64) -> String {
    format!("#{:06x}", c & 0xFF_FFFF)
}

/// Parses `50%` into 50.
pub fn parse_percent(s: &str) -> Option<i64> {
    let n: f64 = s.trim().strip_suffix('%')?.trim().parse().ok()?;
    Some(n.round() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths_round_trip_in_hundredths_of_a_millimetre() {
        for v in [0, 1, 2, 35, 100, 999, 1000, 1234, -250, 21001] {
            assert_eq!(parse_length(&format_length(v)), Some(v), "{v}");
        }
        assert_eq!(format_length(2), "0.002cm");
        assert_eq!(format_length(2000), "2cm");
        assert_eq!(parse_length("1in"), Some(2540));
        assert_eq!(parse_length("0.0008in"), Some(2));
        assert_eq!(parse_length("12pt"), Some(423));
    }

    #[test]
    fn colours_and_points() {
        assert_eq!(parse_color("#00ff00"), Some(0x00FF00));
        assert_eq!(format_color(0xFF00FF), "#ff00ff");
        assert_eq!(format_points(12.0), "12pt");
        assert_eq!(format_points(10.5), "10.5pt");
        assert_eq!(parse_points("10.5pt"), Some(10.5));
    }
}
