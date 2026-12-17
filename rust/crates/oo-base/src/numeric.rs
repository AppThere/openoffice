//! Floating point comparisons with Apache OpenOffice's semantics.
//!
//! Ported from `rtl::math::approxEqual` (`main/sal/inc/rtl/math.hxx`) and `basegfx::fTools`
//! (`main/basegfx/inc/basegfx/numeric/ftools.hxx`).

/// The threshold `fTools::equalZero` uses (`fTools::mfSmallValue` in `main/basegfx`).
pub const SMALL_VALUE: f64 = 0.000_000_001;

/// `rtl::math::approxEqual`: equal, or differing by less than `|a| * 2^-48`.
///
/// As in the C++, a non-zero value is never approximately equal to `0.0`.
pub fn approx_equal(a: f64, b: f64) -> bool {
    const EPSILON: f64 = 1.0 / (16_777_216.0 * 16_777_216.0);
    a == b || (a - b).abs() < a.abs() * EPSILON
}

/// `fTools::equalZero`: `|value| <= SMALL_VALUE`.
pub fn equal_zero(value: f64) -> bool {
    value.abs() <= SMALL_VALUE
}

/// `fTools::equal`: the same as [`approx_equal`].
pub fn equal(a: f64, b: f64) -> bool {
    approx_equal(a, b)
}

/// `fTools::less`: smaller and not [`equal`].
pub fn less(a: f64, b: f64) -> bool {
    a < b && !equal(a, b)
}

/// `fTools::lessOrEqual`: smaller or [`equal`].
pub fn less_or_equal(a: f64, b: f64) -> bool {
    a < b || equal(a, b)
}

/// `fTools::more`: larger and not [`equal`].
pub fn more(a: f64, b: f64) -> bool {
    a > b && !equal(a, b)
}

/// `fTools::moreOrEqual`: larger or [`equal`].
pub fn more_or_equal(a: f64, b: f64) -> bool {
    a > b || equal(a, b)
}

/// `fTools::equal(a, b, small)`: `|a - b| <= small`.
pub fn equal_within(a: f64, b: f64, small: f64) -> bool {
    (a - b).abs() <= small
}

#[cfg(test)]
mod tests {
    use super::*;

    // New tests: AOO has no unit tests for these helpers, so these pin the C++ behaviour.
    #[test]
    fn approx_equal_matches_rtl_math() {
        assert!(approx_equal(1.0, 1.0));
        assert!(approx_equal(0.0, 0.0));
        assert!(
            !approx_equal(1e-300, 0.0),
            "a non-zero value is never approximately 0.0"
        );
        assert!(approx_equal(1.0, 1.0 + 2f64.powi(-50)));
        assert!(!approx_equal(1.0, 1.0 + 2f64.powi(-40)));
    }

    #[test]
    fn equal_zero_uses_small_value() {
        assert!(equal_zero(SMALL_VALUE));
        assert!(equal_zero(-SMALL_VALUE));
        assert!(!equal_zero(2.0 * SMALL_VALUE));
        assert!(equal(3.0, 3.0));
        assert!(equal_within(1.0, 1.05, 0.1));
        assert!(!equal_within(1.0, 1.2, 0.1));
    }
}
