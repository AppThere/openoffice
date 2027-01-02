//! Native digits and numerals: the `[NatNum1]` … `[NatNum11]` modifiers of number formats.
//!
//! Ported from `main/i18npool/source/nativenumber/nativenumbersupplier.cxx` and its tables in
//! `data/numberchar.h`. The C++ keeps the locale's decimal and group separators in mutable
//! statics; here they are passed with each call.

const HALF_WIDTH: usize = 0;
const FULL_WIDTH: usize = 1;
const LOWER_ZH: usize = 2;
const UPPER_ZH: usize = 3;
const UPPER_ZH_TW: usize = 4;
const MODERN_JA: usize = 5;
const TRADITIONAL_JA: usize = 6;
const LOWER_KO: usize = 7;
const UPPER_KO: usize = 8;
const HANGUL_KO: usize = 9;
const INDIC_AR: usize = 10;
const EAST_INDIC_AR: usize = 11;
const HI: usize = 12;
const TH: usize = 13;
const OR: usize = 14;
const MR: usize = 15;
const BN: usize = 16;
const PA: usize = 17;
const GU: usize = 18;
const TA: usize = 19;
const TE: usize = 20;
const KN: usize = 21;
const ML: usize = 22;
const LO: usize = 23;
const BO: usize = 24;
const MY: usize = 25;
const KM: usize = 26;
const MN: usize = 27;
const HE: usize = 28;
const NE: usize = 29;
const DZ: usize = 30;

#[rustfmt::skip]
const NUMBER_CHAR: [[u16; 10]; 31] = [
    [0x0030, 0x0031, 0x0032, 0x0033, 0x0034, 0x0035, 0x0036, 0x0037, 0x0038, 0x0039], // Half Width (Ascii)
    [0xFF10, 0xFF11, 0xFF12, 0xFF13, 0xFF14, 0xFF15, 0xFF16, 0xFF17, 0xFF18, 0xFF19], // Full Width
    [0x3007, 0x4E00, 0x4E8C, 0x4E09, 0x56DB, 0x4E94, 0x516D, 0x4E03, 0x516B, 0x4E5D], // Chinese Lower
    [0x96F6, 0x58F9, 0x8D30, 0x53C1, 0x8086, 0x4F0D, 0x9646, 0x67D2, 0x634C, 0x7396], // S. Chinese Upper
    [0x96F6, 0x58F9, 0x8CB3, 0x53C3, 0x8086, 0x4F0D, 0x9678, 0x67D2, 0x634C, 0x7396], // T. Chinese Upper
    [0x3007, 0x4E00, 0x4E8C, 0x4E09, 0x56DB, 0x4E94, 0x516D, 0x4E03, 0x516B, 0x4E5D], // Japanese Modern
    [0x96F6, 0x58F1, 0x5F10, 0x53C2, 0x56DB, 0x4F0D, 0x516D, 0x4E03, 0x516B, 0x4E5D], // Japanese Trad.
    [0x3007, 0x4E00, 0x4E8C, 0x4E09, 0x56DB, 0x4E94, 0x516D, 0x4E03, 0x516B, 0x4E5D], // Korean Lower
    [0xF9B2, 0x58F9, 0x8CB3, 0x53C3, 0x56DB, 0x4E94, 0x516D, 0x4E03, 0x516B, 0x4E5D], // Korean Upper
    [0xC601, 0xC77C, 0xC774, 0xC0BC, 0xC0AC, 0xC624, 0xC721, 0xCE60, 0xD314, 0xAD6C], // Korean Hangul
    [0x0660, 0x0661, 0x0662, 0x0663, 0x0664, 0x0665, 0x0666, 0x0667, 0x0668, 0x0669], // Arabic Indic
    [0x06F0, 0x06F1, 0x06F2, 0x06F3, 0x06F4, 0x06F5, 0x06F6, 0x06F7, 0x06F8, 0x06F9], // Est. Arabic Indic
    [0x0966, 0x0967, 0x0968, 0x0969, 0x096A, 0x096B, 0x096C, 0x096D, 0x096E, 0x096F], // Indic (Devanagari)
    [0x0E50, 0x0E51, 0x0E52, 0x0E53, 0x0E54, 0x0E55, 0x0E56, 0x0E57, 0x0E58, 0x0E59], // Thai
    [0x0866, 0x0867, 0x0868, 0x0869, 0x086A, 0x086B, 0x086C, 0x086D, 0x086E, 0x086F], // Oriya
    [0x0966, 0x0967, 0x0968, 0x0969, 0x096A, 0x096B, 0x096C, 0x096D, 0x096E, 0x096F], // Marathi
    [0x09E6, 0x09E7, 0x09E8, 0x09E9, 0x09EA, 0x09EB, 0x09EC, 0x09ED, 0x09EE, 0x09EF], // Bengali
    [0x0A66, 0x0A67, 0x0A68, 0x0A69, 0x0A6A, 0x0A6B, 0x0A6C, 0x0A6D, 0x0A6E, 0x0A6F], // Punjabi (Gurmukhi)
    [0x0AE6, 0x0AE7, 0x0AE8, 0x0AE9, 0x0AEA, 0x0AEB, 0x0AEC, 0x0AED, 0x0AEE, 0x0AEF], // Gujarati
    [0x0030, 0x0BE7, 0x0BE8, 0x0BE9, 0x0BEA, 0x0BEB, 0x0BEC, 0x0BED, 0x0BEE, 0x0BEF], // Tamil
    [0x0C66, 0x0C67, 0x0C68, 0x0C69, 0x0C6A, 0x0C6B, 0x0C6C, 0x0C6D, 0x0C6E, 0x0C6F], // Telugu
    [0x0CE6, 0x0CE7, 0x0CE8, 0x0CE9, 0x0CEA, 0x0CEB, 0x0CEC, 0x0CED, 0x0CEE, 0x0CEF], // Kannada
    [0x0DE6, 0x0DE7, 0x0DE8, 0x0DE9, 0x0DEA, 0x0DEB, 0x0DEC, 0x0DED, 0x0DEE, 0x0DEF], // Malayalam
    [0x0ED0, 0x0ED1, 0x0ED2, 0x0ED3, 0x0ED4, 0x0ED5, 0x0ED6, 0x0ED7, 0x0ED8, 0x0ED9], // Lao
    [0x0F20, 0x0F21, 0x0F22, 0x0F23, 0x0F24, 0x0F25, 0x0F26, 0x0F27, 0x0F28, 0x0F29], // Tibetan
    [0x1040, 0x1041, 0x1042, 0x1043, 0x1044, 0x1045, 0x1046, 0x1047, 0x1048, 0x1049], // Myanmar
    [0x17E0, 0x17E1, 0x17E2, 0x17E3, 0x17E4, 0x17E5, 0x17E6, 0x17E7, 0x17E8, 0x17E9], // Khmer
    [0x1810, 0x1811, 0x1812, 0x1813, 0x1814, 0x1815, 0x1816, 0x1817, 0x1818, 0x1819], // Mongolian
    [0x0020, 0x05D0, 0x05D1, 0x05D2, 0x05D3, 0x05D4, 0x05D5, 0x05D6, 0x05D7, 0x05D8], // Hebrew
    [0x0966, 0x0967, 0x0968, 0x0969, 0x096A, 0x096B, 0x096C, 0x096D, 0x096E, 0x096F], // Nepali
    [0x0F20, 0x0F21, 0x0F22, 0x0F23, 0x0F24, 0x0F25, 0x0F26, 0x0F27, 0x0F28, 0x0F29], // Dzongkha
];

#[rustfmt::skip]
const DECIMAL_CHAR: [u16; 31] = [
    0x002E, 0xFF0E, 0xFF0E, 0x70B9, 0x9EDE, 0x30FB, 0x30FB, 0xFF0E, 0x9EDE, 0xC810, 0x066B, 0x066B,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
];

#[rustfmt::skip]
const MINUS_CHAR: [u16; 31] = [
    0x002D, 0xFF0D, 0xFF0D, 0x8D1F, 0x5069, 0x2212, 0x2212, 0xFF0D, 0x5069, 0xFF0D, 0x0000, 0x2212,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
];

#[rustfmt::skip]
const SEPARATOR_CHAR: [u16; 31] = [
    0x002C, 0xFF0C, 0x3001, 0x3001, 0x3001, 0x3001, 0x3001, 0x3001, 0x3001, 0x3001, 0x0000, 0x066C,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
];

const MULTIPLIER_LOWER_ZH: usize = 0;
const MULTIPLIER_UPPER_ZH: usize = 1;
const MULTIPLIER_LOWER_ZH_TW: usize = 2;
const MULTIPLIER_UPPER_ZH_TW: usize = 3;
const MULTIPLIER_LOWER_KO: usize = 4;
const MULTIPLIER_HANGUL_KO: usize = 5;
const MULTIPLIER_MODERN_JA: usize = 6;
const MULTIPLIER_TRADITIONAL_JA: usize = 7;

const EXPONENT_6_CJK: &[i32] = &[12, 8, 4, 3, 2, 1];
#[rustfmt::skip]
const MULTIPLIER_CHAR_6_CJK: [[u16; 6]; 8] = [
    [0x5146, 0x4EBF, 0x4E07, 0x5343, 0x767E, 0x5341], // S. Chinese Lower
    [0x5146, 0x4EBF, 0x4E07, 0x4EDF, 0x4F70, 0x62FE], // S. Chinese Upper
    [0x5146, 0x5104, 0x842C, 0x5343, 0x767E, 0x5341], // T. Chinese Lower
    [0x5146, 0x5104, 0x842C, 0x4EDF, 0x4F70, 0x62FE], // T. Chinese & Korean Upper
    [0x5146, 0x5104, 0x4E07, 0x5343, 0x767E, 0x5341], // Korean Lower
    [0xC870, 0xC5B5, 0xB9CC, 0xCC9C, 0xBC31, 0xC2ED], // Korean Hangul
    [0x5146, 0x5104, 0x4E07, 0x5343, 0x767E, 0x5341], // Japanese Modern
    [0x5146, 0x5104, 0x842C, 0x9621, 0x767E, 0x62FE], // Japanese Traditional
];
const EXPONENT_2_CJK: &[i32] = &[8, 4];
#[rustfmt::skip]
const MULTIPLIER_CHAR_2_CJK: [[u16; 2]; 8] = [
    [0x4EBF, 0x4E07], [0x4EBF, 0x4E07], [0x5104, 0x842C], [0x5104, 0x842C],
    [0x5104, 0x4E07], [0xC5B5, 0xB9CC], [0x5104, 0x4E07], [0x5104, 0x842C],
];
const EXPONENT_7_CJK: &[i32] = &[16, 12, 8, 4, 3, 2, 1];
#[rustfmt::skip]
const MULTIPLIER_CHAR_7_CJK: [[u16; 7]; 8] = [
    [0x4EAC, 0x5146, 0x4EBF, 0x4E07, 0x5343, 0x767E, 0x5341], // S. Chinese Lower
    [0x4EAC, 0x5146, 0x4EBF, 0x4E07, 0x4EDF, 0x4F70, 0x62FE], // S. Chinese Upper
    [0x4EAC, 0x5146, 0x5104, 0x842C, 0x5343, 0x767E, 0x5341], // T. Chinese Lower
    [0x4EAC, 0x5146, 0x5104, 0x842C, 0x4EDF, 0x4F70, 0x62FE], // T. Chinese & Korean Upper
    [0x4EAC, 0x5146, 0x5104, 0x4E07, 0x5343, 0x767E, 0x5341], // Korean Lower
    [0x4EAC, 0xC870, 0xC5B5, 0xB9CC, 0xCC9C, 0xBC31, 0xC2ED], // Korean Hangul
    [0x4EAC, 0x5146, 0x5104, 0x4E07, 0x5343, 0x767E, 0x5341], // Japanese Modern
    [0x4EAC, 0x5146, 0x5104, 0x842C, 0x9621, 0x767E, 0x62FE], // Japanese Traditional
];

const OMIT_ZERO: u16 = 1 << 0;
const OMIT_ONLY_ZERO: u16 = 1 << 1;
const OMIT_ONE_1: u16 = 1 << 2;
const OMIT_ONE_6: u16 = 1 << 7;
const OMIT_ONE_7: u16 = 1 << 8;
const OMIT_ONE: u16 = 0b1111111 << 2;
const OMIT_ALL: u16 = OMIT_ZERO | OMIT_ONE | OMIT_ONLY_ZERO;
const OMIT_ZERO_ONE: u16 = OMIT_ZERO | OMIT_ONE;
const OMIT_ZERO_ONE_67: u16 = OMIT_ZERO | OMIT_ONE_6 | OMIT_ONE_7;

const fn omit_one_check(bit: usize) -> u16 {
    OMIT_ONE_1 << bit
}

#[derive(Clone, Copy)]
enum Mult {
    Six(usize),
    Two(usize),
    Seven(usize),
}

#[derive(Clone, Copy)]
struct Number {
    number: usize,
    mult: Mult,
    flag: u16,
}

impl Number {
    fn exponents(&self) -> &'static [i32] {
        match self.mult {
            Mult::Six(_) => EXPONENT_6_CJK,
            Mult::Two(_) => EXPONENT_2_CJK,
            Mult::Seven(_) => EXPONENT_7_CJK,
        }
    }
    fn multiplier(&self, i: usize) -> u16 {
        match self.mult {
            Mult::Six(m) => MULTIPLIER_CHAR_6_CJK[m][i],
            Mult::Two(m) => MULTIPLIER_CHAR_2_CJK[m][i],
            Mult::Seven(m) => MULTIPLIER_CHAR_7_CJK[m][i],
        }
    }
}

const fn n(number: usize, mult: Mult, flag: u16) -> Number {
    Number { number, mult, flag }
}

const NATNUM4: [Number; 4] = [
    n(LOWER_ZH, Mult::Six(MULTIPLIER_LOWER_ZH), 0),
    n(LOWER_ZH, Mult::Six(MULTIPLIER_LOWER_ZH_TW), 0),
    n(MODERN_JA, Mult::Seven(MULTIPLIER_MODERN_JA), OMIT_ZERO_ONE_67),
    n(LOWER_KO, Mult::Six(MULTIPLIER_LOWER_KO), OMIT_ZERO),
];
const NATNUM5: [Number; 4] = [
    n(UPPER_ZH, Mult::Six(MULTIPLIER_UPPER_ZH), 0),
    n(UPPER_ZH_TW, Mult::Six(MULTIPLIER_UPPER_ZH_TW), 0),
    n(
        TRADITIONAL_JA,
        Mult::Seven(MULTIPLIER_TRADITIONAL_JA),
        OMIT_ZERO_ONE_67,
    ),
    n(UPPER_KO, Mult::Six(MULTIPLIER_UPPER_ZH_TW), OMIT_ZERO),
];
const NATNUM6: [Number; 4] = [
    n(FULL_WIDTH, Mult::Six(MULTIPLIER_LOWER_ZH), 0),
    n(FULL_WIDTH, Mult::Six(MULTIPLIER_LOWER_ZH_TW), 0),
    n(FULL_WIDTH, Mult::Seven(MULTIPLIER_MODERN_JA), OMIT_ZERO_ONE_67),
    n(FULL_WIDTH, Mult::Six(MULTIPLIER_HANGUL_KO), OMIT_ZERO),
];
const NATNUM7: [Number; 4] = [
    n(LOWER_ZH, Mult::Six(MULTIPLIER_LOWER_ZH), OMIT_ALL),
    n(LOWER_ZH, Mult::Six(MULTIPLIER_LOWER_ZH_TW), OMIT_ALL),
    n(MODERN_JA, Mult::Two(MULTIPLIER_MODERN_JA), OMIT_ZERO_ONE),
    n(LOWER_KO, Mult::Six(MULTIPLIER_LOWER_KO), OMIT_ALL),
];
const NATNUM8: [Number; 4] = [
    n(UPPER_ZH, Mult::Six(MULTIPLIER_UPPER_ZH), OMIT_ALL),
    n(UPPER_ZH_TW, Mult::Six(MULTIPLIER_UPPER_ZH_TW), OMIT_ALL),
    n(
        TRADITIONAL_JA,
        Mult::Two(MULTIPLIER_TRADITIONAL_JA),
        OMIT_ZERO_ONE,
    ),
    n(UPPER_KO, Mult::Six(MULTIPLIER_UPPER_ZH_TW), OMIT_ALL),
];
const NATNUM10: Number = n(HANGUL_KO, Mult::Six(MULTIPLIER_HANGUL_KO), OMIT_ZERO);
const NATNUM11: Number = n(HANGUL_KO, Mult::Six(MULTIPLIER_HANGUL_KO), OMIT_ALL);

const NATNUM1_LOCALES: [&str; 25] = [
    "zh_CN", "zh_TW", "ja", "ko", "he", "ar", "th", "hi", "or", "mr", "bn", "pa", "gu", "ta", "te", "kn",
    "ml", "lo", "bo", "my", "km", "mn", "ne", "dz", "fa",
];
const NATNUM1: [usize; 25] = [
    LOWER_ZH,
    LOWER_ZH,
    MODERN_JA,
    LOWER_KO,
    HE,
    INDIC_AR,
    TH,
    HI,
    OR,
    MR,
    BN,
    PA,
    GU,
    TA,
    TE,
    KN,
    ML,
    LO,
    BO,
    MY,
    KM,
    MN,
    NE,
    DZ,
    EAST_INDIC_AR,
];
const NATNUM2: [usize; 5] = [UPPER_ZH, UPPER_ZH_TW, TRADITIONAL_JA, UPPER_KO, HE];

/// `getLanguageNumber`: the row of the locale in the NatNum tables, if it has one.
fn language_number(lang: &str, country: &str) -> Option<usize> {
    if lang == "zh" {
        return Some(if matches!(country, "TW" | "HK" | "MO") {
            1
        } else {
            0
        });
    }
    NATNUM1_LOCALES[2..]
        .iter()
        .position(|l| *l == lang)
        .map(|i| i + 2)
}

/// `NativeNumberSupplier::isValidNatNum`.
pub fn is_valid_natnum(lang: &str, country: &str, mode: u16) -> bool {
    let langnum = language_number(lang, country);
    match mode {
        0 | 3 => true,
        1 => langnum.is_some(),
        2 if langnum == Some(4) => true,
        2 | 4..=8 => matches!(langnum, Some(0..=3)),
        9..=11 => langnum == Some(3),
        _ => false,
    }
}

fn ch(u: u16) -> char {
    char::from_u32(u32::from(u)).unwrap_or('\u{fffd}')
}

fn is_number(c: char) -> bool {
    c.is_ascii_digit()
}

struct Seps {
    decimal: [u16; 31],
    separator: [u16; 31],
}

impl Seps {
    fn new(decimal_sep: char, group_sep: char) -> Self {
        let mut decimal = DECIMAL_CHAR;
        let mut separator = SEPARATOR_CHAR;
        let d = decimal_sep as u32;
        decimal[HALF_WIDTH] = d as u16;
        decimal[FULL_WIDTH] = if !(0x21..=0x7E).contains(&d) {
            0xFF0E
        } else {
            (d + 0xFEE0) as u16
        };
        let s = group_sep as u32;
        separator[HALF_WIDTH] = s as u16;
        separator[FULL_WIDTH] = if !(0x21..=0x7E).contains(&s) {
            0xFF0C
        } else {
            (s + 0xFEE0) as u16
        };
        Seps { decimal, separator }
    }
    fn is_decimal(&self, c: char) -> bool {
        c as u32 == u32::from(self.decimal[HALF_WIDTH])
    }
    fn is_separator(&self, c: char) -> bool {
        c as u32 == u32::from(self.separator[HALF_WIDTH])
    }
}

fn is_minus(c: char) -> bool {
    c == '-'
}

/// `NativeNumberSupplier::getNativeNumberString`: `s` with its ASCII digits, and the decimal
/// and group separators between digits, written in the native numeral system `mode` of the
/// locale. `decimal_sep` and `group_sep` are the locale's.
pub fn native_number_string(
    s: &str,
    lang: &str,
    country: &str,
    mode: u16,
    decimal_sep: char,
    group_sep: char,
) -> String {
    if !is_valid_natnum(lang, country, mode) {
        return s.to_string();
    }
    let langnum = language_number(lang, country).unwrap_or(0);
    let seps = Seps::new(decimal_sep, group_sep);
    let mut number: Option<Number> = None;
    let mut num: Option<usize> = None;
    match mode {
        0 => return native_to_ascii(s, &seps),
        1 => num = Some(NATNUM1[langnum]),
        2 => num = Some(NATNUM2[langnum]),
        3 => num = Some(FULL_WIDTH),
        4 => number = Some(NATNUM4[langnum]),
        5 => number = Some(NATNUM5[langnum]),
        6 => number = Some(NATNUM6[langnum]),
        7 => number = Some(NATNUM7[langnum]),
        8 => number = Some(NATNUM8[langnum]),
        9 => num = Some(HANGUL_KO),
        10 => number = Some(NATNUM10),
        11 => number = Some(NATNUM11),
        _ => {}
    }
    if let Some(number) = number {
        ascii_to_native(s, &number, &seps)
    } else if let Some(num) = num {
        if num == HE {
            hebrew_number_string(s, mode == 2, &seps)
        } else {
            ascii_to_native_char(s, num, &seps)
        }
    } else {
        s.to_string()
    }
}

/// `NativeNumberSupplier::getNativeNumberChar`: one digit in the numeral system `mode`.
pub fn native_number_char(c: char, lang: &str, country: &str, mode: u16) -> char {
    if mode == 0 {
        for row in NUMBER_CHAR.iter() {
            if let Some(j) = row.iter().position(|&u| u32::from(u) == c as u32) {
                return char::from(b'0' + j as u8);
            }
        }
        return c;
    }
    if is_number(c) && is_valid_natnum(lang, country, mode) {
        let langnum = language_number(lang, country).unwrap_or(0);
        let d = (c as u32 - '0' as u32) as usize;
        let row = match mode {
            1 | 4 | 7 => NATNUM1[langnum],
            2 | 5 | 8 => NATNUM2[langnum],
            3 | 6 => FULL_WIDTH,
            9..=11 => HANGUL_KO,
            _ => return c,
        };
        return ch(NUMBER_CHAR[row][d]);
    }
    c
}

/// `NativeNumberSupplier::convertFromXmlAttributes`: the NatNum mode for ODF's
/// `number:transliteration-format` (the native "1") and `number:transliteration-style`.
pub fn natnum_from_xml(format: &str, style: &str) -> u16 {
    let first = format.chars().next();
    let num = first.and_then(|c| NUMBER_CHAR.iter().position(|row| u32::from(row[1]) == c as u32));
    let in1 = |n: usize| NATNUM1.contains(&n);
    let in2 = |n: usize| NATNUM2.contains(&n);
    let Some(num) = num else { return 0 };
    match style {
        "short" => {
            if num == FULL_WIDTH {
                3
            } else if num == HANGUL_KO {
                9
            } else if in1(num) {
                1
            } else if in2(num) {
                2
            } else {
                0
            }
        }
        "medium" => {
            if num == HANGUL_KO {
                11
            } else if num == HE {
                2
            } else if in1(num) {
                7
            } else if in2(num) {
                8
            } else {
                0
            }
        }
        "long" => {
            if num == FULL_WIDTH {
                6
            } else if num == HANGUL_KO {
                10
            } else if in1(num) {
                4
            } else if in2(num) {
                5
            } else {
                0
            }
        }
        _ => 0,
    }
}

fn ascii_to_native_char(s: &str, number: usize, seps: &Seps) -> String {
    let src: Vec<char> = s.chars().collect();
    let n = src.len();
    let mut out = String::with_capacity(s.len() * 3);
    for i in 0..n {
        let c = src[i];
        if is_number(c) {
            out.push(ch(NUMBER_CHAR[number][(c as u32 - '0' as u32) as usize]));
        } else if i + 1 < n && is_number(src[i + 1]) {
            if i > 0 && is_number(src[i - 1]) && seps.is_separator(c) {
                out.push(if seps.separator[number] != 0 {
                    ch(seps.separator[number])
                } else {
                    c
                });
            } else if seps.is_decimal(c) {
                out.push(if seps.decimal[number] != 0 {
                    ch(seps.decimal[number])
                } else {
                    c
                });
            } else if is_minus(c) {
                out.push(if MINUS_CHAR[number] != 0 {
                    ch(MINUS_CHAR[number])
                } else {
                    c
                });
            } else {
                out.push(c);
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// `AsciiToNative_numberMaker`.
#[allow(clippy::too_many_arguments)]
fn number_maker(
    src: &[char],
    mut begin: usize,
    mut len: i32,
    dst: &mut Vec<char>,
    multi_index: i32,
    number: &Number,
    number_char: &[u16; 10],
) -> bool {
    let exps = number.exponents();
    let count = exps.len();
    let multi = if multi_index == -1 {
        0
    } else {
        number.multiplier(multi_index as usize)
    };
    let digit = |c: char| ch(number_char[(c as u32 - '0' as u32) as usize]);
    if len <= exps[count - 1] {
        if exps[count - 1] > 1 {
            let mut not_zero = false;
            for _ in 0..len {
                if not_zero || src[begin] != '0' {
                    dst.push(digit(src[begin]));
                    not_zero = true;
                }
                begin += 1;
            }
            if not_zero && multi > 0 {
                dst.push(ch(multi));
            }
            not_zero
        } else if src[begin] != '0' {
            let omit = if multi_index < 0 {
                0
            } else {
                omit_one_check(multi_index as usize)
            };
            if number.flag & omit == 0 || src[begin] != '1' {
                dst.push(digit(src[begin]));
            }
            if multi > 0 {
                dst.push(ch(multi));
            }
            true
        } else {
            if number.flag & OMIT_ZERO == 0
                && !dst.is_empty()
                && *dst.last().unwrap_or(&' ') != ch(number_char[0])
            {
                dst.push(ch(number_char[0]));
            }
            false
        }
    } else {
        let mut print_power = false;
        #[allow(clippy::needless_range_loop)] // `i == count` is past `exps`' used part
        for i in 1..=count {
            let tmp = len - if i == count { 0 } else { exps[i] };
            if tmp > 0 {
                print_power |= number_maker(
                    src,
                    begin,
                    tmp,
                    dst,
                    if i == count { -1 } else { i as i32 },
                    number,
                    number_char,
                );
                begin += tmp as usize;
                len -= tmp;
            }
        }
        if print_power {
            if !dst.is_empty() && exps[count - 1] == 1 && dst.last() == Some(&ch(number_char[0])) {
                dst.pop();
            }
            if multi > 0 {
                dst.push(ch(multi));
            }
        }
        print_power
    }
}

fn ascii_to_native(s: &str, number: &Number, seps: &Seps) -> String {
    let str: Vec<char> = s.chars().collect();
    let n = str.len();
    if n == 0 {
        return String::new();
    }
    let number_char = &NUMBER_CHAR[number.number];
    let exps = number.exponents();
    let mut out: Vec<char> = Vec::with_capacity(n * 2);
    let mut src: Vec<char> = Vec::new();
    let mut do_decimal = false;
    let mut i = 0;
    while i <= n {
        if i < n && is_number(str[i]) {
            if do_decimal {
                out.push(ch(number_char[(str[i] as u32 - '0' as u32) as usize]));
            } else {
                src.push(str[i]);
            }
        } else {
            if !src.is_empty() {
                if i < n && seps.is_separator(str[i]) && i < n - 1 && is_number(str[i + 1]) {
                    i += 1;
                    continue; // skip comma inside number string
                }
                let len = src.len() as i32;
                let mut not_zero = false;
                let mut begin = 0;
                let mut end = len % exps[0];
                while end <= len {
                    if end != 0 {
                        let before = out.len();
                        not_zero |= number_maker(
                            &src,
                            begin as usize,
                            end - begin,
                            &mut out,
                            if end == len { -1 } else { 0 },
                            number,
                            number_char,
                        );
                        if !out.is_empty()
                            && exps[exps.len() - 1] == 1
                            && out.last() == Some(&ch(number_char[0]))
                        {
                            out.pop();
                        }
                        if not_zero && before == out.len() && end != len {
                            out.push(ch(number.multiplier(0)));
                        }
                    }
                    begin = end;
                    end += exps[0];
                }
                if !not_zero && number.flag & OMIT_ONLY_ZERO == 0 {
                    out.push(ch(number_char[0]));
                }
                src.clear();
            }
            if i < n {
                let c = str[i];
                do_decimal = !do_decimal && seps.is_decimal(c) && i < n - 1 && is_number(str[i + 1]);
                if do_decimal {
                    out.push(if seps.decimal[number.number] != 0 {
                        ch(seps.decimal[number.number])
                    } else {
                        c
                    });
                } else if is_minus(c) && i < n - 1 && is_number(str[i + 1]) {
                    out.push(if MINUS_CHAR[number.number] != 0 {
                        ch(MINUS_CHAR[number.number])
                    } else {
                        c
                    });
                } else if seps.is_separator(c) && i < n - 1 && is_number(str[i + 1]) {
                    out.push(if seps.separator[number.number] != 0 {
                        ch(seps.separator[number.number])
                    } else {
                        c
                    });
                } else {
                    out.push(c);
                }
            }
        }
        i += 1;
    }
    out.into_iter().collect()
}

fn native_to_ascii(s: &str, seps: &Seps) -> String {
    // Only single native digits and separators; the CJK multiplier words are read back by
    // number recognition, which does not need them yet.
    let str: Vec<char> = s.chars().collect();
    let n = str.len();
    let digit_of = |c: char| -> Option<u8> {
        for row in NUMBER_CHAR.iter() {
            if let Some(j) = row.iter().position(|&u| u32::from(u) == c as u32) {
                return Some(j as u8);
            }
        }
        None
    };
    let mut out = String::with_capacity(s.len());
    for i in 0..n {
        let c = str[i];
        let next_is_number = i + 1 < n && digit_of(str[i + 1]).is_some();
        if let Some(d) = digit_of(c) {
            out.push(char::from(b'0' + d));
        } else if next_is_number && seps.separator.iter().any(|&u| u != 0 && u32::from(u) == c as u32) {
            out.push(ch(seps.separator[HALF_WIDTH]));
        } else if next_is_number && seps.decimal.iter().any(|&u| u != 0 && u32::from(u) == c as u32) {
            out.push(ch(seps.decimal[HALF_WIDTH]));
        } else if next_is_number && MINUS_CHAR.iter().any(|&u| u != 0 && u32::from(u) == c as u32) {
            out.push('-');
        } else {
            out.push(c);
        }
    }
    out
}

const HEBREW: [(u16, i32); 23] = [
    (0x05ea, 400),
    (0x05ea, 400),
    (0x05e9, 300),
    (0x05e8, 200),
    (0x05e7, 100),
    (0x05e6, 90),
    (0x05e4, 80),
    (0x05e2, 70),
    (0x05e1, 60),
    (0x05e0, 50),
    (0x05de, 40),
    (0x05dc, 30),
    (0x05db, 20),
    (0x05d9, 10),
    (0x05d8, 9),
    (0x05d7, 8),
    (0x05d6, 7),
    (0x05d5, 6),
    (0x05d4, 5),
    (0x05d3, 4),
    (0x05d2, 3),
    (0x05d1, 2),
    (0x05d0, 1),
];

fn make_hebrew(value: i64, out: &mut Vec<char>, is_last: bool, geresh: bool) {
    let mut num = (value % 1000) as i32;
    if value > 1000 {
        make_hebrew(value / 1000, out, num != 0, geresh);
        out.push(' ');
    }
    if num == 0 {
        let word: &[u16] = if value == 1000 {
            &[0x05d0, 0x05dc, 0x05e3]
        } else if is_last {
            &[0x05d0, 0x05dc, 0x05e4, 0x05d9, 0x05dd]
        } else {
            &[0x05d0, 0x05dc, 0x05e4, 0x05d9]
        };
        out.extend(word.iter().map(|&u| ch(u)));
    } else {
        let mut chars = 0;
        let mut j = 0;
        while num > 0 && j < HEBREW.len() {
            if num - HEBREW[j].1 >= 0 {
                chars += 1;
                if num == 15 || num == 16 {
                    j += 1;
                }
                num -= HEBREW[j].1;
                out.push(ch(HEBREW[j].0));
            }
            j += 1;
        }
        if geresh {
            if chars > 1 {
                let at = out.len() - 1;
                out.insert(at, '\u{05f4}');
            } else if chars == 1 {
                out.push('\u{05f3}');
            }
        }
    }
}

fn hebrew_number_string(s: &str, geresh: bool, seps: &Seps) -> String {
    let src: Vec<char> = s.chars().collect();
    let mut value: i64 = 0;
    let mut count = 0;
    let mut i = 0;
    while i < src.len() {
        let c = src[i];
        if is_number(c) {
            count += 1;
            if count >= 20 {
                return s.to_string();
            }
            value = value * 10 + i64::from(c as u32 - '0' as u32);
        } else if !((seps.is_separator(c) && count > 0) || (is_minus(c) && count == 0)) {
            break;
        }
        i += 1;
    }
    if value > 0 {
        let mut out = Vec::new();
        make_hebrew(value, &mut out, true, geresh);
        out.extend(&src[i..]);
        out.into_iter().collect()
    } else {
        s.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // New tests: AOO has no unit tests for the native number supplier. Expected strings are what
    // Calc shows for these cells in the corpus (Calc_6.sxc, CalcDoc.sxc).
    #[test]
    fn chinese_lower_characters() {
        assert_eq!(
            native_number_string("12,345.48", "zh", "CN", 1, '.', ','),
            "一二、三四五．四八"
        );
    }

    #[test]
    fn thai_and_arabic_digits() {
        assert_eq!(
            native_number_string("12,345.68", "th", "TH", 1, '.', ','),
            "๑๒,๓๔๕.๖๘"
        );
        assert_eq!(
            native_number_string("12,345.68", "hi", "IN", 1, '.', ','),
            "१२,३४५.६८"
        );
    }

    #[test]
    fn chinese_upper_text() {
        assert_eq!(
            native_number_string("12,345.48", "zh", "TW", 2, '.', ','),
            "壹貳、參肆伍點肆捌"
        );
    }

    #[test]
    fn xml_attributes() {
        assert_eq!(natnum_from_xml("一", "short"), 1);
        assert_eq!(natnum_from_xml("壹", "short"), 2);
        assert_eq!(natnum_from_xml("１", "long"), 6);
        assert_eq!(natnum_from_xml("일", "medium"), 11);
        assert_eq!(natnum_from_xml("1", "short"), 0);
    }
}
