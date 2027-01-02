//! The number formatter (`SvNumberFormatter`): the built-in formats of each locale and the
//! lookup that turns a format code into a format, reusing a built-in one when the code matches
//! it, as Calc does when it loads a document.

use std::collections::HashMap;

use rso_i18n::localedata::{self, FormatElement, FormatUsage, LocaleData};

use crate::format::NumberFormat;
use crate::keywords::{Keywords, NF_KEY_BOOLEAN};
use crate::scan::DigitGroupingIterator;
use crate::types::*;

/// `NF_INDEX_TABLE_ENTRIES`: locale codes with a lower `formatindex` fill the fixed slots.
const NF_INDEX_TABLE_ENTRIES: u16 = 50;

// `NfIndexTableOffset`: the fixed slots of built-in formats, which are the `formatindex`
// values of locale data.
pub const NF_NUMBER_STANDARD: u16 = 0;
pub const NF_NUMBER_SYSTEM: u16 = 5;
pub const NF_FRACTION_1: u16 = 10;
pub const NF_DATE_SYSTEM_SHORT: u16 = 18;
pub const NF_DATE_SYSTEM_LONG: u16 = 19;
pub const NF_DATE_SYS_DDMMYY: u16 = 20;
pub const NF_DATE_SYS_DDMMYYYY: u16 = 21;
pub const NF_DATE_SYS_DMMMYY: u16 = 22;
pub const NF_DATE_SYS_DMMMYYYY: u16 = 23;
pub const NF_DATE_DIN_DMMMYYYY: u16 = 24;
pub const NF_DATE_SYS_DMMMMYYYY: u16 = 25;
pub const NF_DATE_DIN_DMMMMYYYY: u16 = 26;
pub const NF_DATE_SYS_NNDMMMYY: u16 = 27;
pub const NF_DATE_SYS_NNDMMMMYYYY: u16 = 29;
pub const NF_DATE_SYS_NNNNDMMMMYYYY: u16 = 30;
pub const NF_DATE_SYS_MMYY: u16 = 34;
pub const NF_DATE_SYS_DDMMM: u16 = 35;
pub const NF_DATETIME_SYSTEM_SHORT_HHMM: u16 = 46;
pub const NF_DATETIME_SYS_DDMMYYYY_HHMMSS: u16 = 47;
pub const NF_BOOLEAN: u16 = 48;
pub const NF_TEXT: u16 = 49;

/// `LANGUAGE_ENGLISH_US`.
pub const LANGUAGE_ENGLISH_US: u16 = 0x0409;

/// One locale's formats: its keywords and its built-in formats in the order the formatter
/// inserts them.
struct Table {
    loc: &'static LocaleData,
    kw: Keywords,
    builtins: Vec<NumberFormat>,
    /// The `NfIndexTableOffset` of each built-in format in a fixed slot.
    offsets: Vec<Option<u16>>,
}

/// Parses format codes and keeps each locale's built-in formats.
#[derive(Default)]
pub struct Formatter {
    tables: HashMap<u16, Table>,
}

impl Formatter {
    pub fn new() -> Self {
        Self::default()
    }

    fn table(&mut self, lang: u16) -> &Table {
        self.tables.entry(lang).or_insert_with(|| build(lang))
    }

    /// The locale's built-in formats (`ImpGenerateFormats`): General first, then the fixed
    /// slots of each usage, Boolean and Text, then the locale's additional codes.
    pub fn builtins(&mut self, lang: u16) -> &[NumberFormat] {
        &self.table(lang).builtins
    }

    /// The locale's General format (`ZF_STANDARD`).
    pub fn general(&mut self, lang: u16) -> NumberFormat {
        self.table(lang).builtins[0].clone()
    }

    /// `GetKeyword`: a keyword as the locale writes it in format codes, such as `JJJJ` for
    /// the year in German.
    pub fn keyword(&mut self, lang: u16, key: i16) -> String {
        self.table(lang).kw.get(key).to_string()
    }

    /// `GetStandardName`: the locale's name for General, such as `Standard`.
    pub fn standard_name(&mut self, lang: u16) -> String {
        self.table(lang).kw.name_standard.clone()
    }

    /// `GetFormatIndex`: the built-in format in a fixed slot (an `NfIndexTableOffset`).
    pub fn builtin(&mut self, lang: u16, offset: u16) -> Option<NumberFormat> {
        let t = self.table(lang);
        let i = t.offsets.iter().position(|o| *o == Some(offset))?;
        Some(t.builtins[i].clone())
    }

    /// `GetIndexTableOffset` of the format `GetEntryKey` finds for a code: the fixed slot of
    /// the first built-in format with that code, if there is one.
    pub fn offset_of_code(&mut self, lang: u16, code: &str) -> Option<u16> {
        let t = self.table(lang);
        let i = t.builtins.iter().position(|b| b.code() == code)?;
        t.offsets[i]
    }

    /// `GetStandardFormat(eType, eLnge)`: the format a cell of a type gets when its own
    /// format doesn't fit, the locale's default one of that type.
    pub fn standard_format(&mut self, typ: i16, lang: u16) -> NumberFormat {
        let slot = match typ {
            NUMBERFORMAT_FRACTION => Some(NF_FRACTION_1),
            NUMBERFORMAT_LOGICAL => Some(NF_BOOLEAN),
            NUMBERFORMAT_TEXT => Some(NF_TEXT),
            NUMBERFORMAT_DATE | NUMBERFORMAT_TIME | NUMBERFORMAT_DATETIME | NUMBERFORMAT_PERCENT
            | NUMBERFORMAT_SCIENTIFIC | NUMBERFORMAT_CURRENCY => None,
            _ => Some(0),
        };
        if let Some(f) = slot.and_then(|o| self.builtin(lang, o)) {
            return f;
        }
        // ImpGetDefaultFormat: the first standard built-in format of the type.
        let t = self.table(lang);
        t.builtins
            .iter()
            .find(|b| b.is_standard() && b.format_type() & !NUMBERFORMAT_DEFINED == typ)
            .unwrap_or(&t.builtins[0])
            .clone()
    }

    /// `GenerateFormat` for a number: `nLeading` zeros (or `#`), the locale's grouping, and
    /// `prec` decimals.
    pub fn generate_number_code(&mut self, lang: u16, thousand: bool, prec: u16, leading: u16) -> String {
        let loc = self.table(lang).loc;
        let mut grouping = DigitGroupingIterator::new(loc.digit_grouping());
        let first = grouping.get() as usize;
        let th = loc.thousand_sep;
        let mut s: Vec<String> = Vec::new();
        let mut out = String::new();
        if leading == 0 {
            out.push('#');
            if thousand {
                out.push_str(th);
                out.extend(std::iter::repeat_n('#', first));
            }
        } else {
            // Built from the right, as AOO inserts at the front.
            for i in 0..usize::from(leading) {
                if thousand && i > 0 && i == grouping.pos() as usize {
                    s.push(th.to_string());
                    grouping.advance();
                }
                s.push("0".to_string());
            }
            if thousand && usize::from(leading) < first + 1 {
                for i in usize::from(leading)..first + 1 {
                    if i % first == 0 {
                        s.push(th.to_string());
                    }
                    s.push("#".to_string());
                }
            }
            for p in s.iter().rev() {
                out.push_str(p);
            }
        }
        if prec > 0 {
            out.push_str(loc.decimal_sep);
            out.extend(std::iter::repeat_n('0', usize::from(prec)));
        }
        out
    }

    /// The format for `code` in `lang` (`PutEntry`): the built-in format when the parsed code
    /// is one of the locale's, else a new one. `Err` carries the position of a syntax error.
    pub fn format(&mut self, code: &str, lang: u16) -> Result<NumberFormat, usize> {
        let t = self.table(lang);
        if let Some(b) = t.builtins.iter().find(|b| b.code() == code) {
            return Ok(b.clone());
        }
        let f = NumberFormat::with_keywords(code, lang, t.loc, &t.kw)?;
        if let Some(b) = t.builtins.iter().find(|b| b.code() == f.code()) {
            return Ok(b.clone());
        }
        Ok(f)
    }
}

/// `ImpAdjustFormatCodeDefault`: keeps one default per group, preferring a medium code, then a
/// long one. Returns the flags and the index of the default.
fn adjust_defaults(codes: &[&FormatElement]) -> (Vec<bool>, usize) {
    let mut def: Vec<bool> = codes.iter().map(|c| c.default).collect();
    let (mut n_def, mut n_medium) = (None, None);
    for (i, c) in codes.iter().enumerate() {
        if !def[i] {
            continue;
        }
        match c.kind {
            "medium" => {
                n_def = Some(i);
                n_medium = Some(i);
            }
            kind => {
                if kind == "long" && n_medium.is_none() {
                    n_def = Some(i);
                }
                if n_def.is_none() {
                    n_def = Some(i);
                }
                def[i] = false;
            }
        }
    }
    let n = n_def.unwrap_or(0);
    if let Some(d) = def.get_mut(n) {
        *d = true;
    }
    (def, n)
}

fn build(lang: u16) -> Table {
    let loc = localedata::locale_for_id(lang);
    let kw = Keywords::new(loc);
    let mut builtins = Vec::new();
    let mut offsets = Vec::new();
    let push = |code: &str, standard: bool, offset: Option<u16>, builtins: &mut Vec<NumberFormat>, offsets: &mut Vec<Option<u16>>| {
        if let Ok(mut f) = NumberFormat::with_keywords(code, lang, loc, &kw) {
            if standard {
                f.set_standard();
            }
            builtins.push(f);
            offsets.push(offset);
        }
    };

    let group = |u: FormatUsage| -> Vec<&'static FormatElement> {
        loc.formats.iter().filter(|f| f.usage == u).collect()
    };
    // General.
    let fixed = group(FormatUsage::FixedNumber);
    if let Some(g) = fixed.iter().find(|f| f.index == 0) {
        push(g.code, true, Some(0), &mut builtins, &mut offsets);
    }
    match builtins.first_mut() {
        Some(g) => g.set_type(NUMBERFORMAT_NUMBER),
        None => {
            let mut g = NumberFormat::with_keywords(&kw.name_standard, lang, loc, &kw)
                .expect("the General keyword parses");
            g.set_type(NUMBERFORMAT_NUMBER);
            g.set_standard();
            builtins.push(g);
            offsets.push(Some(0));
        }
    }
    for usage in [
        FormatUsage::FixedNumber,
        FormatUsage::ScientificNumber,
        FormatUsage::PercentNumber,
        FormatUsage::FractionNumber,
        FormatUsage::Currency,
        FormatUsage::Date,
        FormatUsage::Time,
        FormatUsage::DateTime,
    ] {
        let codes = group(usage);
        let (def, _) = adjust_defaults(&codes);
        for (c, d) in codes.iter().zip(def) {
            if c.index < NF_INDEX_TABLE_ENTRIES && !(usage == FormatUsage::FixedNumber && c.index == 0)
            {
                push(c.code, d, Some(c.index), &mut builtins, &mut offsets);
            }
        }
    }
    let mut boolean =
        NumberFormat::with_keywords(kw.get(NF_KEY_BOOLEAN), lang, loc, &kw).expect("BOOLEAN parses");
    boolean.set_type(NUMBERFORMAT_LOGICAL);
    boolean.set_standard();
    builtins.push(boolean);
    offsets.push(Some(NF_BOOLEAN));
    let mut text = NumberFormat::with_keywords("@", lang, loc, &kw).expect("@ parses");
    text.set_type(NUMBERFORMAT_TEXT);
    text.set_standard();
    builtins.push(text);
    offsets.push(Some(NF_TEXT));

    // ImpGenerateAdditionalFormats: the codes past the fixed slots, with no default.
    let all: Vec<&FormatElement> = loc.formats.iter().collect();
    let (mut def, n) = adjust_defaults(&all);
    def[n] = false;
    for (c, d) in all.iter().zip(def) {
        if c.index >= NF_INDEX_TABLE_ENTRIES {
            push(c.code, d, None, &mut builtins, &mut offsets);
        }
    }
    Table { loc, kw, builtins, offsets }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn general_is_standard_and_zero_is_not() {
        let mut f = Formatter::new();
        assert_eq!(f.format("General", LANGUAGE_ENGLISH_US).unwrap().output(0.1).text, "0.1");
        assert_eq!(f.format("0", LANGUAGE_ENGLISH_US).unwrap().output(12.5).text, "13");
        assert_eq!(f.format("BOOLEAN", LANGUAGE_ENGLISH_US).unwrap().output(1.0).text, "TRUE");
        assert_eq!(f.format("Standard", 0x0407).unwrap().output(1.5).text, "1,5");
    }
}
