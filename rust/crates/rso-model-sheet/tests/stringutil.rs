//! Ports of `main/sc/test/stringutiltests.cxx`, with a few more cases.

use rso_model_sheet::stringutil::parse_simple_number;

/// `StringUtilsTest.TestSignThenThousandSeparator`.
#[test]
fn sign_then_thousand_separator() {
    assert_eq!(parse_simple_number("+,123", '.', ','), None);
    assert_eq!(parse_simple_number("-,123", '.', ','), None);
}

#[test]
fn plain_numbers() {
    assert_eq!(parse_simple_number("1,234.5", '.', ','), Some(1234.5));
    assert_eq!(parse_simple_number("-12", '.', ','), Some(-12.0));
    assert_eq!(parse_simple_number("1,23", '.', ','), None);
    assert_eq!(parse_simple_number("12 345,5", ',', '\u{A0}'), Some(12345.5));
    assert_eq!(parse_simple_number("1.5.", '.', ','), None);
    assert_eq!(parse_simple_number("1,234,5.0", '.', ','), None);
}
