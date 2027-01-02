//! Number to text conversion and rounding with Apache OpenOffice's exact rules.
//!
//! Ported from `main/sal/rtl/source/math.cxx` (`doubleToString`, `rtl_math_round`,
//! `rtl_math_approxValue`). Every number AOO shows in a cell goes through these, so the digit
//! loop, its correction table and the carry handling are kept as they are in the C++.

/// `rtl_math_StringFormat`: how [`double_to_string`] lays the number out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StringFormat {
    /// `E` or `F`, whichever the exponent calls for (`rtl_math_StringFormat_Automatic`).
    Automatic,
    /// Scientific: `d.dddE+ddd`.
    E,
    /// Fixed: `ddd.ddd`.
    F,
    /// `E` or `F` like `printf("%G")`.
    G,
}

/// `rtl_math_DecimalPlaces_Max`: as many decimals as 15 significant digits allow.
pub const DECIMAL_PLACES_MAX: i32 = 0x7ff_ffff;

/// `rtl_math_RoundingMode`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoundingMode {
    /// Half away from zero, corrected for representation error.
    Corrected,
    /// Towards zero.
    Down,
    /// Away from zero.
    Up,
    /// Towards minus infinity.
    Floor,
    /// Towards plus infinity.
    Ceiling,
    /// Half towards zero.
    HalfDown,
    /// Half away from zero.
    HalfUp,
    /// Half to even.
    HalfEven,
}

const N10S: [[f64; 16]; 2] = [
    [
        1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15, 1e16,
    ],
    [
        1e-1, 1e-2, 1e-3, 1e-4, 1e-5, 1e-6, 1e-7, 1e-8, 1e-9, 1e-10, 1e-11, 1e-12, 1e-13, 1e-14,
        1e-15, 1e-16,
    ],
];

const KORR_VAL: [f64; 16] = [
    0.0, 9e-1, 9e-2, 9e-3, 9e-4, 9e-5, 9e-6, 9e-7, 9e-8, 9e-9, 9e-10, 9e-11, 9e-12, 9e-13, 9e-14,
    9e-15,
];

const ROUND_VAL: [f64; 16] = [
    5.0e+0, 0.5e+0, 0.5e-1, 0.5e-2, 0.5e-3, 0.5e-4, 0.5e-5, 0.5e-6, 0.5e-7, 0.5e-8, 0.5e-9,
    0.5e-10, 0.5e-11, 0.5e-12, 0.5e-13, 0.5e-14,
];

/// `getN10Exp`: `10^exp`, from a table for `|exp| <= 16`.
pub fn pow10(exp: i32) -> f64 {
    if exp < 0 {
        if -exp <= 16 {
            N10S[1][(-exp - 1) as usize]
        } else {
            10f64.powi(exp)
        }
    } else if exp > 0 {
        if exp <= 16 {
            N10S[0][(exp - 1) as usize]
        } else {
            10f64.powi(exp)
        }
    } else {
        1.0
    }
}

/// `rtl::math::doubleToString`.
///
/// `groups` is the digit grouping (`[3, 0]` for thousands), used only when `group_sep` is set.
pub fn double_to_string(
    value: f64,
    format: StringFormat,
    dec_places: i32,
    dec_sep: char,
    groups: Option<&[i32]>,
    group_sep: Option<char>,
    erase_trailing_zeros: bool,
) -> String {
    let mut value = value;
    let mut format = format;
    let mut dec_places = dec_places;
    let sign = value.is_sign_negative();
    if sign {
        value = -value;
    }
    if value.is_nan() {
        return "NaN".into();
    }
    if value.is_infinite() {
        return if sign { "-INF".into() } else { "INF".into() };
    }

    let mut exp: i32 = 0;
    if value > 0.0 {
        exp = value.log10().floor() as i32;
        value /= pow10(exp);
    }

    match format {
        StringFormat::Automatic => {
            let prec;
            if exp <= -15 || exp >= 15 {
                prec = 14;
                format = StringFormat::E;
            } else {
                prec = if exp < 14 { 15 - exp - 1 } else { 15 };
                format = StringFormat::F;
            }
            if dec_places == DECIMAL_PLACES_MAX {
                dec_places = prec;
            }
        }
        StringFormat::G => {
            if dec_places == DECIMAL_PLACES_MAX {
                dec_places = 6;
            }
            if exp < -4 || exp >= dec_places {
                dec_places = (dec_places - 1).max(1);
                format = StringFormat::E;
            } else {
                dec_places = (dec_places - exp - 1).max(0);
                format = StringFormat::F;
            }
        }
        _ => {}
    }

    let mut digits = dec_places + 1;
    if format == StringFormat::F {
        digits += exp;
    }
    if digits >= 0 {
        value += ROUND_VAL[digits.min(15) as usize];
        if value >= 10.0 {
            value = 1.0;
            exp += 1;
            if format == StringFormat::F {
                digits += 1;
            }
        }
    }

    let groups: &[i32] = match (groups, group_sep) {
        (Some(g), Some(_)) => g,
        _ => &[],
    };
    let group_sep = group_sep.unwrap_or(',');
    let group = |i: usize| groups.get(i).copied().unwrap_or(0);

    let mut buf: Vec<char> = Vec::new();
    if sign {
        buf.push('-');
    }
    let mut has_dec = false;
    let mut dec_pos: i32;
    if format == StringFormat::F {
        if exp < 0 {
            buf.push('0');
            if dec_places > 0 {
                buf.push(dec_sep);
                has_dec = true;
            }
            let mut i = if digits <= 0 { dec_places } else { -exp - 1 };
            while i > 0 {
                buf.push('0');
                i -= 1;
            }
            dec_pos = 0;
        } else {
            dec_pos = exp + 1;
        }
    } else {
        dec_pos = 1;
    }

    let mut grouping: i32 = 0;
    let mut selector: usize = 0;
    let mut exceed: i32 = 0;
    if dec_pos > 1 && group(0) != 0 {
        while grouping + group(selector) < dec_pos {
            grouping += group(selector);
            if group(selector + 1) != 0 {
                if grouping + group(selector + 1) >= dec_pos {
                    break;
                }
                selector += 1;
            } else if exceed == 0 {
                exceed = grouping;
            }
        }
    }

    if digits > 0 {
        let mut i = 0;
        loop {
            if i < 15 {
                let digit = if digits - 1 == 0 && i > 0 && i < 14 {
                    (value + KORR_VAL[15 - i]).floor() as i32
                } else {
                    (value + 1e-15) as i32
                };
                if digit >= 10 {
                    // The digit rounded up to the next decade: carry into what is printed.
                    let len = buf.len() as i64 - 1;
                    if len == -1 {
                        buf.clear();
                        if format == StringFormat::F {
                            buf.extend(['1', '0']);
                        } else {
                            buf.extend(['1', dec_sep, '0']);
                            exp += 1;
                            has_dec = true;
                        }
                    } else {
                        let mut j = len;
                        while j >= 0 {
                            let c = buf[j as usize];
                            if c != dec_sep {
                                if c != '9' {
                                    buf[j as usize] = char::from_u32(c as u32 + 1).unwrap_or(c);
                                    break;
                                }
                                buf[j as usize] = '0';
                                if j == 0 {
                                    if format == StringFormat::F {
                                        buf.insert(0, '1');
                                    } else {
                                        buf[0] = '1';
                                        exp += 1;
                                    }
                                }
                            }
                            j -= 1;
                        }
                        buf.push('0');
                    }
                    value = 0.0;
                } else {
                    buf.push(char::from(b'0' + digit as u8));
                    value = (value - f64::from(digit)) * 10.0;
                }
            } else {
                buf.push('0');
            }
            digits -= 1;
            if digits == 0 {
                break;
            }
            if dec_pos != 0 {
                dec_pos -= 1;
                if dec_pos == 0 {
                    buf.push(dec_sep);
                    has_dec = true;
                } else if dec_pos == grouping {
                    buf.push(group_sep);
                    grouping -= group(selector);
                    if selector > 0 && grouping < exceed {
                        selector -= 1;
                    }
                }
            }
            i += 1;
        }
    }

    if !has_dec && format == StringFormat::F {
        loop {
            dec_pos -= 1;
            if dec_pos <= 0 {
                break;
            }
            if dec_pos == grouping {
                buf.push(group_sep);
                grouping -= group(selector);
                if selector > 0 && grouping < exceed {
                    selector -= 1;
                }
            }
            buf.push('0');
        }
    }

    if erase_trailing_zeros && has_dec && !buf.is_empty() {
        while buf.last() == Some(&'0') {
            buf.pop();
        }
        if buf.last() == Some(&dec_sep) {
            buf.pop();
        }
    }

    if format == StringFormat::E {
        if buf.is_empty() {
            buf.push('1');
        }
        buf.push('E');
        if exp < 0 {
            exp = -exp;
            buf.push('-');
        } else {
            buf.push('+');
        }
        buf.push(char::from(b'0' + (exp / 100) as u8));
        exp %= 100;
        buf.push(char::from(b'0' + (exp / 10) as u8));
        buf.push(char::from(b'0' + (exp % 10) as u8));
    }
    buf.into_iter().collect()
}

/// `rtl::math::round`.
pub fn round(value: f64, dec_places: i32, mode: RoundingMode) -> f64 {
    if value == 0.0 {
        return value;
    }
    let sign = value.is_sign_negative();
    let mut value = if sign { -value } else { value };
    let mut fac = 0.0;
    if dec_places != 0 {
        if !(-20..=20).contains(&dec_places) || value > f64::MAX / 1e20 {
            return if sign { -value } else { value };
        }
        fac = pow10(dec_places);
        value *= fac;
    }
    value = match mode {
        RoundingMode::Corrected => {
            let exp = if value > 0.0 {
                value.log10().floor() as i32
            } else {
                0
            };
            let mut index = 15 - exp;
            if index > 15 {
                index = 15;
            } else if index <= 1 {
                index = 0;
            }
            (value + 0.5 + KORR_VAL[index as usize]).floor()
        }
        RoundingMode::Down => approx_floor(value),
        RoundingMode::Up => approx_ceil(value),
        RoundingMode::Floor => {
            if sign {
                approx_ceil(value)
            } else {
                approx_floor(value)
            }
        }
        RoundingMode::Ceiling => {
            if sign {
                approx_floor(value)
            } else {
                approx_ceil(value)
            }
        }
        RoundingMode::HalfDown => {
            let f = value.floor();
            if value - f <= 0.5 { f } else { value.ceil() }
        }
        RoundingMode::HalfUp => {
            let f = value.floor();
            if value - f < 0.5 { f } else { value.ceil() }
        }
        RoundingMode::HalfEven => {
            let x = value + 1.0 / f64::EPSILON;
            x - 1.0 / f64::EPSILON
        }
    };
    if dec_places != 0 {
        value /= fac;
    }
    if sign { -value } else { value }
}

/// `rtl::math::approxValue`: the value rounded to 15 significant digits.
pub fn approx_value(value: f64) -> f64 {
    if value == 0.0 || !value.is_finite() {
        return value;
    }
    let orig = value;
    let sign = value.is_sign_negative();
    let mut value = if sign { -value } else { value };
    let exp = 14 - value.log10().floor() as i32;
    let fac = pow10(exp);
    value *= fac;
    if !value.is_finite() {
        return orig;
    }
    value = round(value, 0, RoundingMode::Corrected);
    value /= fac;
    if !value.is_finite() {
        return orig;
    }
    if sign { -value } else { value }
}

/// `rtl::math::approxFloor`.
pub fn approx_floor(value: f64) -> f64 {
    approx_value(value).floor()
}

/// `rtl::math::approxCeil`.
pub fn approx_ceil(value: f64) -> f64 {
    approx_value(value).ceil()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn auto(v: f64) -> String {
        double_to_string(
            v,
            StringFormat::Automatic,
            DECIMAL_PLACES_MAX,
            '.',
            None,
            None,
            true,
        )
    }

    // New tests: AOO's test-rtl-math.cxx covers only stringToDouble, so these pin the C++ behaviour.
    #[test]
    fn automatic_format() {
        assert_eq!(auto(0.0), "0");
        assert_eq!(auto(1.0), "1");
        assert_eq!(auto(-1.5), "-1.5");
        assert_eq!(auto(0.1), "0.1");
        assert_eq!(auto(123456789012345.0), "123456789012345");
        assert_eq!(auto(1e15), "1E+015");
        assert_eq!(auto(1.5e-20), "1.5E-020");
        assert_eq!(auto(0.1 + 0.2), "0.3");
    }

    #[test]
    fn fixed_with_groups() {
        let s = double_to_string(
            1234567.891,
            StringFormat::F,
            2,
            '.',
            Some(&[3, 0]),
            Some(','),
            false,
        );
        assert_eq!(s, "1,234,567.89");
        let s = double_to_string(99.995, StringFormat::F, 2, '.', None, None, false);
        assert_eq!(s, "100.00");
        let s = double_to_string(0.5, StringFormat::F, 0, '.', None, None, false);
        assert_eq!(s, "1");
    }

    #[test]
    fn rounding() {
        assert_eq!(round(2.5, 0, RoundingMode::Corrected), 3.0);
        assert_eq!(round(-2.5, 0, RoundingMode::Corrected), -3.0);
        assert_eq!(round(1.005, 2, RoundingMode::Corrected), 1.01);
        assert_eq!(round(2.5, 0, RoundingMode::HalfEven), 2.0);
        assert_eq!(approx_value(0.1 + 0.2), 0.3);
    }
}
