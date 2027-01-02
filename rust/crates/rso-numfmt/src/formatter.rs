//! The number formatter (`SvNumberFormatter`): the built-in formats of each locale and the
//! lookup that turns a format code into a format, reusing a built-in one when the code matches
//! it, as Calc does when it loads a document.

use std::collections::HashMap;

use rso_i18n::localedata::{
    self, FormatElement, FormatUsage, LANGUAGE_DONTKNOW, LANGUAGE_SYSTEM, LocaleData,
};

use crate::format::NumberFormat;
use crate::input::{DEFAULT_YEAR_2000, Intl, Scanner, Ymd};
use crate::keywords::{Keywords, NF_KEY_BOOLEAN, NF_KEY_FALSE, NF_KEY_RED, NF_KEY_TRUE};
use crate::scan::DigitGroupingIterator;
use crate::types::*;

/// `NF_INDEX_TABLE_ENTRIES`: locale codes with a lower `formatindex` fill the fixed slots.
const NF_INDEX_TABLE_ENTRIES: u16 = 50;

// `NfIndexTableOffset`: the fixed slots of built-in formats, which are the `formatindex`
// values of locale data.
pub const NF_NUMBER_STANDARD: u16 = 0;
pub const NF_NUMBER_SYSTEM: u16 = 5;
pub const NF_SCIENTIFIC_000E000: u16 = 6;
pub const NF_PERCENT_DEC2: u16 = 9;
pub const NF_FRACTION_1: u16 = 10;
pub const NF_FRACTION_2: u16 = 11;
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
pub const NF_TIME_HHMMSS: u16 = 40;
pub const NF_TIME_HH_MMSS: u16 = 43;
pub const NF_TIME_MMSS00: u16 = 44;
pub const NF_TIME_HH_MMSS00: u16 = 45;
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

/// Parses format codes, keeps each locale's built-in formats and reads typed input.
pub struct Formatter {
    tables: HashMap<u16, Table>,
    null_date: Ymd,
    today: Option<Ymd>,
    year_2000: u16,
}

impl Default for Formatter {
    fn default() -> Self {
        Formatter {
            tables: HashMap::new(),
            null_date: Ymd {
                year: 1899,
                month: 12,
                day: 30,
            },
            today: None,
            year_2000: DEFAULT_YEAR_2000,
        }
    }
}

/// What `Formatter::recognize` made of input.
#[derive(Clone, Debug)]
pub struct Input {
    /// The number; days since the null date for dates and times.
    pub value: f64,
    /// `NUMBERFORMAT_*`: what the input was, `NUMBERFORMAT_TEXT` for a number too large to
    /// keep.
    pub typ: i16,
    /// The format the cell gets when the input doesn't fit its own (`F_Index` changed).
    pub format: Option<NumberFormat>,
}

/// `SvNumberFormatter::IsCompatible`: whether input of type `new` keeps a format of type
/// `old`.
pub fn is_compatible(old: i16, new: i16) -> bool {
    if old == new || old == NUMBERFORMAT_DEFINED {
        return true;
    }
    match new {
        NUMBERFORMAT_NUMBER => matches!(
            old,
            NUMBERFORMAT_PERCENT
                | NUMBERFORMAT_CURRENCY
                | NUMBERFORMAT_SCIENTIFIC
                | NUMBERFORMAT_FRACTION
                | NUMBERFORMAT_DEFINED
        ),
        NUMBERFORMAT_DATE | NUMBERFORMAT_TIME => old == NUMBERFORMAT_DATETIME,
        NUMBERFORMAT_DATETIME => matches!(old, NUMBERFORMAT_TIME | NUMBERFORMAT_DATE),
        _ => false,
    }
}

fn system_today() -> Ymd {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    // 1 January 1970 is Julian day 2440588.
    let d = rso_i18n::calendar::date_from_jdn(2_440_588 + (secs / 86_400) as i64);
    Ymd {
        year: d.year,
        month: d.month,
        day: d.day,
    }
}

impl Formatter {
    pub fn new() -> Self {
        Self::default()
    }

    /// `ChangeNullDate`: the day the value 0 is.
    pub fn set_null_date(&mut self, date: Ymd) {
        self.null_date = date;
    }

    /// The day input without a year or month takes them from; the system date if unset.
    pub fn set_today(&mut self, date: Ymd) {
        self.today = Some(date);
    }

    /// `SetYear2000`: the first year two-digit years mean.
    pub fn set_year_2000(&mut self, year: u16) {
        self.year_2000 = year;
    }

    /// `IsNumberFormat`: what `text` typed into a cell with `format` (General of `lang` when
    /// `None`) means, or `None` for text.
    pub fn recognize(&mut self, text: &str, format: Option<&NumberFormat>, lang: u16) -> Option<Input> {
        let (f_type, lang) = match format {
            None => (NUMBERFORMAT_NUMBER, lang),
            Some(f) => {
                let t = f.format_type() & !NUMBERFORMAT_DEFINED;
                (if t == 0 { NUMBERFORMAT_DEFINED } else { t }, f.language())
            }
        };
        if f_type == NUMBERFORMAT_TEXT {
            return None;
        }
        let today = self.today.unwrap_or_else(system_today);
        let (null_date, year_2000) = (self.null_date, self.year_2000);
        let t = self.table(lang);
        let loc = t.loc;
        let true_str = t.kw.get(NF_KEY_TRUE).to_string();
        let false_str = t.kw.get(NF_KEY_FALSE).to_string();
        let currency = loc.default_currency().map_or("", |c| c.symbol);
        let intl = Intl {
            loc,
            true_str: &true_str,
            false_str: &false_str,
            currency,
            null_date,
            today,
            year_2000,
        };
        // AOO scans with the cell's format, General when it has none.
        let general;
        let scan_format = match format {
            Some(f) => f,
            None => {
                general = self.general(lang);
                &general
            }
        };
        let r = Scanner::new(&intl).recognize(text, f_type, Some(scan_format))?;
        let mut out = Input {
            value: r.value,
            typ: r.typ,
            format: None,
        };
        if !is_compatible(f_type, r.typ) {
            let slot = if r.typ == NUMBERFORMAT_TIME {
                if r.dec_pos != 0 {
                    Some(if r.nums > 3 || r.value < 0.0 {
                        NF_TIME_HH_MMSS00
                    } else {
                        NF_TIME_MMSS00
                    })
                } else if r.value >= 1.0 || r.value < 0.0 {
                    Some(NF_TIME_HH_MMSS)
                } else {
                    None
                }
            } else {
                None
            };
            out.format = Some(match slot.and_then(|s| self.builtin(lang, s)) {
                Some(f) => f,
                None => self.standard_format(r.typ, lang),
            });
        }
        Some(out)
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
            NUMBERFORMAT_DATE
            | NUMBERFORMAT_TIME
            | NUMBERFORMAT_DATETIME
            | NUMBERFORMAT_PERCENT
            | NUMBERFORMAT_SCIENTIFIC
            | NUMBERFORMAT_CURRENCY => None,
            _ => Some(0),
        };
        if let Some(f) = slot.and_then(|o| self.builtin(lang, o)) {
            return f;
        }
        if typ == NUMBERFORMAT_CURRENCY
            && let Some(code) = self.default_currency_code(lang)
            && let Ok(mut f) = self.format(&code, lang)
        {
            f.set_standard();
            return f;
        }
        // ImpGetDefaultFormat: the first standard built-in format of the type, or AOO's
        // old fixed standard of the type.
        let t = self.table(lang);
        if let Some(f) = t
            .builtins
            .iter()
            .find(|b| b.is_standard() && b.format_type() & !NUMBERFORMAT_DEFINED == typ)
        {
            return f.clone();
        }
        let fixed = match typ {
            NUMBERFORMAT_DATE => NF_DATE_SYSTEM_SHORT,
            NUMBERFORMAT_TIME => NF_TIME_HHMMSS,
            NUMBERFORMAT_DATETIME => NF_DATETIME_SYSTEM_SHORT_HHMM,
            NUMBERFORMAT_PERCENT => NF_PERCENT_DEC2,
            NUMBERFORMAT_SCIENTIFIC => NF_SCIENTIFIC_000E000,
            _ => NF_NUMBER_STANDARD,
        };
        self.builtin(lang, fixed)
            .unwrap_or_else(|| self.table(lang).builtins[0].clone())
    }

    /// `ImpGetDefaultCurrencyFormat`: the code AOO makes for the locale's default currency,
    /// the default of `GetCurrencyFormatStrings`: decimals, with the negative part in red.
    pub fn default_currency_code(&mut self, lang: u16) -> Option<String> {
        let t = self.table(lang);
        let loc = t.loc;
        let red = format!("[{}]", t.kw.get(NF_KEY_RED));
        let curr = loc.default_currency()?;
        // NfCurrencyEntry::BuildSymbolString.
        let mut sym = String::from("[$");
        if curr.symbol.contains(['-', ']']) {
            sym.push('"');
            sym.push_str(curr.symbol);
            sym.push('"');
        } else {
            sym.push_str(curr.symbol);
        }
        if lang != LANGUAGE_DONTKNOW && lang != LANGUAGE_SYSTEM {
            sym.push_str(&format!("-{lang:X}"));
        }
        sym.push(']');
        // Impl_BuildFormatStringNumChars.
        let mut num = format!("#{}##0", loc.thousand_sep);
        if curr.digits > 0 {
            num.push_str(loc.decimal_sep);
            num.extend(std::iter::repeat_n('0', usize::from(curr.digits)));
        }
        let (pos_form, neg_form) = loc.curr_formats();
        let positive = match pos_form {
            0 => format!("{sym}{num}"),
            1 => format!("{num}{sym}"),
            2 => format!("{sym} {num}"),
            _ => format!("{num} {sym}"),
        };
        let negative = match neg_form {
            0 => format!("({sym}{num})"),
            1 => format!("-{sym}{num}"),
            2 => format!("{sym}-{num}"),
            3 => format!("{sym}{num}-"),
            4 => format!("({num}{sym})"),
            5 => format!("-{num}{sym}"),
            6 => format!("{num}-{sym}"),
            7 => format!("{num}{sym}-"),
            8 => format!("-{num} {sym}"),
            9 => format!("-{sym} {num}"),
            10 => format!("{num} {sym}-"),
            11 => format!("{sym} -{num}"),
            12 => format!("{sym} {num}-"),
            13 => format!("{num}- {sym}"),
            14 => format!("({sym} {num})"),
            _ => format!("({num} {sym})"),
        };
        Some(format!("{positive};{red}{negative}"))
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
                if thousand && i > 0 && i == grouping.pos() {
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
    let push = |code: &str,
                standard: bool,
                offset: Option<u16>,
                builtins: &mut Vec<NumberFormat>,
                offsets: &mut Vec<Option<u16>>| {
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
            if c.index < NF_INDEX_TABLE_ENTRIES && !(usage == FormatUsage::FixedNumber && c.index == 0) {
                push(c.code, d, Some(c.index), &mut builtins, &mut offsets);
            }
        }
    }
    // The fractions are AOO's own, not the locale's.
    push("# ?/?", false, Some(NF_FRACTION_1), &mut builtins, &mut offsets);
    push("# ??/??", false, Some(NF_FRACTION_2), &mut builtins, &mut offsets);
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
    Table {
        loc,
        kw,
        builtins,
        offsets,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn general_is_standard_and_zero_is_not() {
        let mut f = Formatter::new();
        assert_eq!(
            f.format("General", LANGUAGE_ENGLISH_US).unwrap().output(0.1).text,
            "0.1"
        );
        assert_eq!(
            f.format("0", LANGUAGE_ENGLISH_US).unwrap().output(12.5).text,
            "13"
        );
        assert_eq!(
            f.format("BOOLEAN", LANGUAGE_ENGLISH_US).unwrap().output(1.0).text,
            "TRUE"
        );
        assert_eq!(f.format("Standard", 0x0407).unwrap().output(1.5).text, "1,5");
    }
}
