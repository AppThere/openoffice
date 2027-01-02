//! One number format: a format code split into up to four subformats, and the text a value or
//! a string shows with it. A port of `SvNumberformat` (`svl/source/numbers/zformat.cxx`).
//!
//! Strings are edited as `Vec<char>`, as AOO edits its UTF-16 `String`s by index.

use rso_base::math::{self, RoundingMode, StringFormat};
use rso_i18n::calendar;
use rso_i18n::localedata::{self, LANGUAGE_DONTKNOW, LocaleData};
use rso_i18n::natnum;

use crate::keywords::*;
use crate::scan::{DigitGroupingIterator, FormatInfo, Scanner};
use crate::types::*;

/// `SvNumberFormatter::UNLIMITED_PRECISION`: the General format shows up to 10 decimals. A
/// document can set another standard precision (`style:decimal-places` on its default cell
/// style), which [`NumberFormat::output_prec`] takes.
pub const UNLIMITED_PRECISION: u16 = u16::MAX;

thread_local! {
    /// The standard precision of the output in progress, for `General` inside other formats
    /// (AOO reads it from the scanner, which the whole formatter shares).
    static STD_PREC: std::cell::Cell<u16> = const { std::cell::Cell::new(UNLIMITED_PRECISION) };
}
const UPPER_PRECISION: u16 = 300;
const EXP_LOWER_BOUND: f64 = 1.0e-4;
const D_MAX_U_LONG: f64 = 4_294_967_295.0;
const MAX_FRACTION_PREC: u16 = 3;
const D_EPS: f64 = 1.0e-2;
const D_MAX_D_BY_100: f64 = 1.7e306;
const D_MIN_M_BY_1000: f64 = 2.3e-305;
/// `FLAG_STANDARD_IN_FORMAT`: `nThousand` of a subformat that holds the General keyword.
const FLAG_STANDARD_IN_FORMAT: u16 = 1000;
const ERROR_STRING: &str = "###";

/// Days between the spreadsheet null date, 1899-12-30, and the calendar epoch, 1970-01-01.
const NULL_DATE_TO_EPOCH: f64 = 25569.0;

const LANGUAGE_KOREAN: u16 = 0x0412;
const LANGUAGE_THAI: u16 = 0x041E;

// Bracketed prefix types (`BRACKET_SYMBOLTYPE_*`).
const BRACKET_FORMAT: i16 = -1;
const BRACKET_COLOR: i16 = -2;
const BRACKET_ERROR: i16 = -3;
const BRACKET_DBNUM1: i16 = -4;
const BRACKET_DBNUM9: i16 = -12;
const BRACKET_LOCALE: i16 = -13;
const BRACKET_NATNUM0: i16 = -14;
const BRACKET_NATNUM19: i16 = -33;

fn is_bracketed_prefix(t: i16) -> bool {
    t > 0
        || t == BRACKET_COLOR
        || (BRACKET_DBNUM9..=BRACKET_DBNUM1).contains(&t)
        || t == BRACKET_LOCALE
        || (BRACKET_NATNUM19..=BRACKET_NATNUM0).contains(&t)
}

/// Character widths in units of a space, for `_x` blanks (`cCharWidths`).
const CHAR_WIDTHS: [u8; 96] = [
    1, 1, 1, 2, 2, 3, 2, 1, 1, 1, 1, 2, 1, 1, 1, 1, //
    2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1, 1, 2, 2, 2, 2, //
    3, 2, 2, 2, 2, 2, 2, 3, 2, 1, 2, 2, 2, 3, 3, 3, //
    2, 3, 2, 2, 2, 2, 2, 3, 2, 2, 2, 1, 1, 1, 2, 2, //
    1, 2, 2, 2, 2, 2, 1, 2, 2, 1, 1, 2, 1, 3, 2, 2, //
    2, 2, 1, 2, 1, 2, 2, 2, 2, 2, 2, 1, 1, 1, 2, 1,
];

/// `InsertBlanks`: the spaces that stand for the width of `c`. Returns the position after them.
fn insert_blanks(r: &mut Vec<char>, mut pos: usize, c: char) -> usize {
    let c = c as u32;
    if c >= 32 {
        let n = if c <= 127 {
            CHAR_WIDTHS[(c - 32) as usize]
        } else {
            2
        };
        for _ in 0..n {
            r.insert(pos, ' ');
            pos += 1;
        }
    }
    pos
}

fn ins(r: &mut Vec<char>, pos: usize, s: &str) {
    let pos = pos.min(r.len());
    r.splice(pos..pos, s.chars());
}

fn char_at(s: &str, i: usize) -> char {
    s.chars().nth(i).unwrap_or('\0')
}

fn clen(s: &str) -> usize {
    s.chars().count()
}

fn get_prec_exp(mut abs: f64) -> i64 {
    if !(1e-7..=1e7).contains(&abs) {
        return abs.log10().floor() as i64 + 1;
    }
    let mut n = 1;
    while abs < 1.0 {
        abs *= 10.0;
        n -= 1;
    }
    while abs >= 10.0 {
        abs /= 10.0;
        n += 1;
    }
    n
}

fn to_f(v: f64, places: i32, dec: char) -> String {
    math::double_to_string(v, StringFormat::F, places, dec, None, None, false)
}

fn gcd(mut x: u64, mut y: u64) -> u64 {
    if y == 0 {
        return x;
    }
    let mut z = x % y;
    while z != 0 {
        x = y;
        y = z;
        z = x % y;
    }
    y
}

fn gcd_round(mut x: u64, mut y: u64) -> u64 {
    if y == 0 {
        return x;
    }
    let mut z = x % y;
    while z as f64 / y as f64 > D_EPS {
        x = y;
        y = z;
        z = x % y;
    }
    y
}

/// `SvNumberNatNum`: a subformat's `[NatNumN]`, `[DBNumN]` and `[$-xxx]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NatNum {
    pub lang: u16,
    pub num: u8,
    pub dbnum: bool,
    pub date: bool,
    pub set: bool,
}

impl Default for NatNum {
    fn default() -> Self {
        NatNum {
            lang: LANGUAGE_DONTKNOW,
            num: 0,
            dbnum: false,
            date: false,
            set: false,
        }
    }
}

impl NatNum {
    fn is_complete(&self) -> bool {
        self.set && self.lang != LANGUAGE_DONTKNOW
    }

    fn set_num(&mut self, n: u8, dbnum: bool) {
        self.num = n;
        self.dbnum = dbnum;
        self.set = true;
    }

    /// `GetNatNum`: the native number mode, with `[DBNumN]` mapped.
    pub fn natnum(&self) -> u8 {
        if self.dbnum {
            map_dbnum_to_natnum(self.num, self.lang, self.date)
        } else {
            self.num
        }
    }
}

/// `SvNumberNatNum::MapDBNumToNatNum`.
fn map_dbnum_to_natnum(dbnum: u8, lang: u16, date: bool) -> u8 {
    let lang = lang & 0x03FF;
    if date {
        // AOO compares the masked language with the unmasked LANGUAGE_KOREAN, so DBNum4 never
        // maps to 9 here.
        if dbnum == 4 && lang == LANGUAGE_KOREAN {
            9
        } else if dbnum <= 3 {
            dbnum
        } else {
            0
        }
    } else {
        match (dbnum, lang) {
            (1, 0x04) => 4,
            (1, 0x11) | (1, 0x12) => 1,
            (2, 0x04) => 5,
            (2, 0x11) => 4,
            (2, 0x12) => 2,
            (3, 0x04) => 6,
            (3, 0x11) => 5,
            (3, 0x12) => 3,
            (4, 0x11) => 7,
            (4, 0x12) => 9,
            _ => 0,
        }
    }
}

/// `HasStringNegativeSign`: a `-` at the start or the end of a string, blanks aside.
pub(crate) fn has_string_negative_sign(s: &str) -> bool {
    let t = s.trim_matches(' ');
    t.starts_with('-') || t.ends_with('-')
}

/// The order of day, month and year in dates (`DateFormat`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DateOrder {
    Mdy,
    Dmy,
    Ymd,
}

impl DateOrder {
    /// `LocaleDataWrapper::scanDateFormatImpl`: the order in a date code, reading the
    /// translated keywords of some European languages.
    pub fn scan(code: &str) -> DateOrder {
        let find = |c: char| code.find(c);
        let (mut d, mut m, mut y) = (find('D'), find('M'), find('Y'));
        if d.is_none() || m.is_none() || y.is_none() {
            if m.is_none() {
                m = find('K');
                if m.is_some() {
                    d = find('P');
                    y = find('V');
                }
            } else if d.is_none() {
                d = find('T');
                if d.is_some() {
                    y = find('J');
                } else {
                    y = find('A');
                    if y.is_some() {
                        d = find('J').or_else(|| find('G'));
                    }
                }
            } else {
                y = find('A').or_else(|| find('J'));
            }
        }
        let len = code.len();
        let (d, m, y) = (d.unwrap_or(len), m.unwrap_or(len), y.unwrap_or(len));
        if d <= m && m <= y {
            DateOrder::Dmy
        } else if m <= d && d <= y {
            DateOrder::Mdy
        } else if y <= m && m <= d {
            DateOrder::Ymd
        } else {
            DateOrder::Dmy
        }
    }

    /// `LocaleDataWrapper::getDateFormat` (`long` false) and `getLongDateFormat` (true): the
    /// order of the locale's edit date format, or of its long date format.
    fn of_locale_impl(loc: &LocaleData, long: bool) -> DateOrder {
        use rso_i18n::localedata::FormatUsage;
        let dates: Vec<_> = loc
            .formats
            .iter()
            .filter(|f| f.usage == FormatUsage::Date)
            .collect();
        if dates.is_empty() {
            return DateOrder::Dmy;
        }
        let (mut edit, mut def, mut medium, mut lng) = (None, None, None, None);
        for (i, f) in dates.iter().enumerate() {
            if edit.is_none() && f.index == 21 {
                edit = Some(i);
            }
            if def.is_none() && f.default {
                def = Some(i);
            }
            match f.kind {
                "medium" => {
                    if f.default {
                        def = Some(i);
                        medium = Some(i);
                    } else if medium.is_none() {
                        medium = Some(i);
                    }
                }
                "long" if (f.default || lng.is_none()) => {
                    lng = Some(i);
                }
                _ => {}
            }
        }
        let edit = edit.unwrap_or_else(|| def.or(medium).or(lng).unwrap_or(0));
        let df = DateOrder::scan(dates[edit].code);
        if !long || dates[edit].kind == "long" {
            return df;
        }
        lng.map_or(df, |l| DateOrder::scan(dates[l].code))
    }

    /// `getDateFormat`: the order of the locale's short dates.
    pub fn of_locale(loc: &LocaleData) -> DateOrder {
        Self::of_locale_impl(loc, false)
    }

    /// `getLongDateFormat`: the order of the locale's long dates.
    pub fn of_locale_long(loc: &LocaleData) -> DateOrder {
        Self::of_locale_impl(loc, true)
    }
}

/// `ImpSvNumFor`: one subformat.
#[derive(Clone, Debug)]
struct NumFor {
    info: FormatInfo,
    color: Option<u32>,
    color_name: String,
    natnum: NatNum,
}

impl Default for NumFor {
    fn default() -> Self {
        NumFor {
            info: FormatInfo {
                scanned_type: NUMBERFORMAT_UNDEFINED,
                ..FormatInfo::default()
            },
            color: None,
            color_name: String::new(),
            natnum: NatNum::default(),
        }
    }
}

impl NumFor {
    fn count(&self) -> usize {
        self.info.types.len()
    }
}

/// What a value shows with a format: its text and, if the subformat sets one, its color
/// (`0xRRGGBB`; `u32::MAX` for a `[COLORn]` user color).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Output {
    pub text: String,
    pub color: Option<u32>,
}

/// `SvNumberformat`.
#[derive(Clone, Debug)]
pub struct NumberFormat {
    code: String,
    loc: &'static LocaleData,
    lang: u16,
    true_str: String,
    false_str: String,
    cur_abbrev: String,
    num_for: [NumFor; 4],
    typ: i16,
    standard: bool,
    op1: LimitOp,
    op2: LimitOp,
    limit1: f64,
    limit2: f64,
}

impl NumberFormat {
    /// Parses `code` in the language `lang` (a `LanguageType`). `Err` carries the position
    /// of the error (`nCheckPos`).
    pub fn new(code: &str, lang: u16) -> Result<NumberFormat, usize> {
        let loc = localedata::locale_for_id(lang);
        let kw = Keywords::new(loc);
        Self::with_keywords(code, lang, loc, &kw)
    }

    /// As [`NumberFormat::new`], with the locale's keywords already built.
    pub fn with_keywords(
        code: &str,
        lang: u16,
        loc: &'static LocaleData,
        kw: &Keywords,
    ) -> Result<NumberFormat, usize> {
        let mut sc = Scanner::new(loc, kw);
        let mut f = NumberFormat {
            code: String::new(),
            loc,
            lang,
            true_str: kw.get(NF_KEY_TRUE).to_string(),
            false_str: kw.get(NF_KEY_FALSE).to_string(),
            cur_abbrev: kw.cur_abbrev.clone(),
            num_for: Default::default(),
            typ: NUMBERFORMAT_DEFINED,
            standard: false,
            op1: LimitOp::No,
            op2: LimitOp::No,
            limit1: 0.0,
            limit2: 0.0,
        };
        let mut s: Vec<char> = code.chars().collect();
        if loc.thousand_sep == "\u{a0}" {
            for c in s.iter_mut() {
                if *c == '\u{a0}' {
                    *c = ' ';
                }
            }
        }
        let mut cancel = false;
        let mut condition = false;
        let mut symbol_type;
        let mut pos = 0usize;
        let mut check_pos = 0usize;
        let mut index = 0usize;
        while index < 4 && !cancel {
            let mut sym = String::new();
            let mut pos_old = pos;
            loop {
                symbol_type = f.next_symbol(&mut s, &mut pos, &mut sym, kw);
                if symbol_type > 0 {
                    // condition
                    if index == 0 && !condition {
                        condition = true;
                        f.op1 = limit_op(symbol_type);
                    } else if index == 1 && condition {
                        f.op2 = limit_op(symbol_type);
                    } else {
                        cancel = true;
                        check_pos = pos_old;
                    }
                    if !cancel {
                        let (n_chars, num) = get_number(&mut s, &mut pos);
                        let number;
                        if n_chars > 0 {
                            match parse_limit(&num, loc) {
                                Some(v) => number = v,
                                None => {
                                    number = 0.0;
                                    pos -= n_chars;
                                    s.drain(pos..pos + n_chars);
                                    s.insert(pos, '0');
                                    pos += 1;
                                }
                            }
                        } else {
                            number = 0.0;
                            s.insert(pos, '0');
                            pos += 1;
                        }
                        if index == 0 {
                            f.limit1 = number;
                        } else {
                            f.limit2 = number;
                        }
                        if s.get(pos) == Some(&']') {
                            pos += 1;
                        } else {
                            cancel = true;
                            check_pos = pos;
                        }
                    }
                    pos_old = pos;
                } else if is_bracketed_prefix(symbol_type) {
                    let nf = &mut f.num_for[index];
                    if symbol_type == BRACKET_COLOR {
                        if nf.color.is_some() {
                            cancel = true;
                            check_pos = pos_old;
                        } else {
                            let color = sc.get_color(&mut sym);
                            nf.color = color;
                            nf.color_name = sym.clone();
                            if color.is_none() {
                                cancel = true;
                                check_pos = pos_old;
                            }
                        }
                    } else if (BRACKET_NATNUM19..=BRACKET_NATNUM0).contains(&symbol_type) {
                        if nf.natnum.set {
                            cancel = true;
                            check_pos = pos_old;
                        } else {
                            let n = (BRACKET_NATNUM0 - symbol_type) as u8;
                            sym = format!("NatNum{n}");
                            nf.natnum.set_num(n, false);
                        }
                    } else if (BRACKET_DBNUM9..=BRACKET_DBNUM1).contains(&symbol_type) {
                        if nf.natnum.set {
                            cancel = true;
                            check_pos = pos_old;
                        } else {
                            let n = (1 + BRACKET_DBNUM1 - symbol_type) as u8;
                            sym = format!("DBNum{n}");
                            nf.natnum.set_num(n, true);
                        }
                    } else if symbol_type == BRACKET_LOCALE {
                        if nf.natnum.lang != LANGUAGE_DONTKNOW {
                            cancel = true;
                            check_pos = pos_old;
                        } else {
                            let chars: Vec<char> = sym.chars().collect();
                            let l = get_language_type(&chars, 2);
                            if l == LANGUAGE_DONTKNOW {
                                cancel = true;
                                check_pos = pos_old;
                            } else {
                                sym = format!("$-{l:X}");
                                nf.natnum.lang = l;
                            }
                        }
                    }
                    if !cancel {
                        s.splice(pos_old..pos, sym.chars());
                        pos = pos_old + clen(&sym);
                        s.insert(pos, ']');
                        s.insert(pos_old, '[');
                        pos += 2;
                        pos_old = pos;
                    }
                }
                if cancel || !is_bracketed_prefix(symbol_type) {
                    break;
                }
            }
            if !cancel {
                if symbol_type == BRACKET_FORMAT {
                    if index == 1 && f.op1 == LimitOp::No {
                        f.op1 = LimitOp::Gt;
                    } else if index == 2 && f.op2 == LimitOp::No {
                        f.op2 = LimitOp::Lt;
                    }
                    if !sym.is_empty() {
                        let mut str_pos = sc.scan_format(&mut sym);
                        let anz = sc.res_count();
                        if anz == 0 {
                            str_pos = 1;
                        }
                        if str_pos == 0 {
                            let nf = &mut f.num_for[index];
                            if sc.natnum != 0 && !nf.natnum.set {
                                sym.insert_str(0, &format!("[NatNum{}]", sc.natnum));
                                nf.natnum.set_num(sc.natnum as u8, false);
                            }
                            if nf.natnum.natnum() == 1
                                && lang == LANGUAGE_THAI
                                && nf.natnum.lang == LANGUAGE_DONTKNOW
                            {
                                sym.insert_str(0, &format!("[$-{lang:X}]"));
                                nf.natnum.lang = lang;
                            }
                            s.splice(pos_old..pos, sym.chars());
                            pos = pos_old + clen(&sym);
                            if pos < s.len() {
                                s.insert(pos, ';');
                                pos += 1;
                            }
                            nf.info = sc.info();
                            if index == 0 {
                                f.typ = nf.info.scanned_type;
                            } else if index == 3 {
                                nf.info.scanned_type = NUMBERFORMAT_TEXT;
                            } else if nf.info.scanned_type != f.typ {
                                f.typ = NUMBERFORMAT_DEFINED;
                            }
                        } else {
                            check_pos = pos_old + str_pos;
                            cancel = true;
                        }
                    }
                } else if symbol_type == BRACKET_ERROR {
                    check_pos = pos_old;
                    cancel = true;
                } else if is_bracketed_prefix(symbol_type) {
                    check_pos = pos_old + 1;
                    cancel = true;
                }
            }
            if cancel && check_pos == 0 {
                check_pos = 1;
            }
            let nf = &mut f.num_for[index];
            if !cancel && nf.natnum.set && nf.natnum.lang == LANGUAGE_DONTKNOW {
                nf.natnum.lang = lang;
            }
            if s.len() == pos {
                if index == 2 && symbol_type == BRACKET_FORMAT && pos > 0 && s[pos - 1] == ';' {
                    f.num_for[3].info.scanned_type = NUMBERFORMAT_TEXT;
                }
                cancel = true;
            }
            let nf = &mut f.num_for[index];
            if nf.natnum.set {
                nf.natnum.date = nf.info.scanned_type & NUMBERFORMAT_DATE != 0;
            }
            index += 1;
        }
        if condition && check_pos == 0 {
            let last = s.last().copied();
            let standard_name = kw.name_standard.clone();
            let mut add_general = |f: &mut NumberFormat, at: usize, s: &mut Vec<char>, semi: bool| {
                let mut add = standard_name.clone();
                if sc.scan_format(&mut add) == 0 && sc.res_count() > 0 {
                    f.num_for[at].info = sc.info();
                    if semi {
                        s.push(';');
                    }
                    s.extend(add.chars());
                }
            };
            // `index` is one past the last subformat the loop saw.
            let n_index = index - 1;
            if n_index == 1 && f.num_for[0].count() == 0 && last != Some(';') {
                add_general(&mut f, 0, &mut s, false);
            } else if n_index == 1
                && f.num_for[1].count() == 0
                && last != Some(';')
                && (f.num_for[0].count() > 1
                    || (f.num_for[0].count() == 1 && f.num_for[0].info.types[0] != NF_KEY_GENERAL))
            {
                add_general(&mut f, 1, &mut s, true);
            } else if n_index == 2 && f.num_for[2].count() == 0 && last != Some(';') && f.op2 != LimitOp::No {
                add_general(&mut f, 2, &mut s, true);
            }
        }
        if check_pos != 0 {
            return Err(check_pos);
        }
        f.code = s.into_iter().collect();
        if f.num_for[2].count() == 0
            && f.op1 == LimitOp::Gt
            && f.op2 == LimitOp::No
            && f.limit1 == 0.0
            && f.limit2 == 0.0
        {
            f.op1 = LimitOp::Ge;
        }
        Ok(f)
    }

    /// `ImpNextSymbol`: the next bracketed prefix or subformat of the code.
    fn next_symbol(&self, s: &mut Vec<char>, pos: &mut usize, sym: &mut String, kw: &Keywords) -> i16 {
        #[derive(PartialEq)]
        enum St {
            Stop,
            Start,
            GetCon,
            GetString,
            GetPrefix,
            GetTime,
            GetBracketed,
        }
        let mut symbol_type = BRACKET_FORMAT;
        let mut letter = ' ';
        let mut state = St::Start;
        sym.clear();
        let first_of = |k: i16| kw.get(k).chars().next().unwrap_or('\0');
        let (kh, kmi, ks) = (first_of(NF_KEY_H), first_of(NF_KEY_MI), first_of(NF_KEY_S));
        while *pos < s.len() && state != St::Stop {
            let c = s[*pos];
            *pos += 1;
            match state {
                St::Start => {
                    if c == '[' {
                        state = St::GetBracketed;
                        sym.push(c);
                    } else if c == ';' {
                        state = St::GetString;
                        *pos -= 1;
                        symbol_type = BRACKET_FORMAT;
                    } else if c == ']' {
                        state = St::Stop;
                        symbol_type = BRACKET_ERROR;
                    } else if c == ' ' {
                        s.remove(*pos - 1);
                        *pos -= 1;
                    } else {
                        sym.push(c);
                        state = St::GetString;
                        symbol_type = BRACKET_FORMAT;
                    }
                }
                St::GetBracketed => match c {
                    '<' | '>' | '=' => {
                        sym.retain(|x| x != '[');
                        sym.push(c);
                        letter = c;
                        state = St::GetCon;
                        symbol_type = match c {
                            '<' => LimitOp::Lt as i16,
                            '>' => LimitOp::Gt as i16,
                            _ => LimitOp::Eq as i16,
                        };
                    }
                    ' ' => {
                        s.remove(*pos - 1);
                        *pos -= 1;
                    }
                    '$' => {
                        if s.get(*pos) == Some(&'-') {
                            sym.retain(|x| x != '[');
                            symbol_type = BRACKET_LOCALE;
                            state = St::GetPrefix;
                        } else {
                            symbol_type = BRACKET_FORMAT;
                            state = St::GetString;
                        }
                        sym.push(c);
                    }
                    '~' => {
                        symbol_type = BRACKET_FORMAT;
                        sym.push(c);
                        state = St::GetString;
                    }
                    _ => {
                        let at = *pos - 1;
                        let upper_of = |n: usize| -> String {
                            upper(&s[at..(at + n).min(s.len())].iter().collect::<String>())
                        };
                        let up_natnum = upper_of(6);
                        let up_dbnum = upper_of(5);
                        let c_upper = up_natnum.chars().next().unwrap_or('\0');
                        let natnum_num = to_i32(&s[(at + 6).min(s.len())..]);
                        let c_dbnum = s.get(at + 5).copied().unwrap_or('\0');
                        if up_natnum == "NATNUM" && (0..=19).contains(&natnum_num) {
                            sym.retain(|x| x != '[');
                            *pos -= 1;
                            sym.extend(s[*pos..(*pos + 7).min(s.len())].iter());
                            *pos += 7;
                            symbol_type = BRACKET_NATNUM0 - natnum_num as i16;
                            state = St::GetPrefix;
                        } else if up_dbnum == "DBNUM" && ('1'..='9').contains(&c_dbnum) {
                            sym.retain(|x| x != '[');
                            *pos -= 1;
                            sym.extend(s[*pos..(*pos + 6).min(s.len())].iter());
                            *pos += 6;
                            symbol_type = BRACKET_DBNUM1 - (c_dbnum as i16 - '1' as i16);
                            state = St::GetPrefix;
                        } else if c_upper == kh || c_upper == kmi || c_upper == ks {
                            sym.push(c);
                            state = St::GetTime;
                            letter = c;
                        } else {
                            sym.retain(|x| x != '[');
                            sym.push(c);
                            symbol_type = BRACKET_COLOR;
                            state = St::GetPrefix;
                        }
                    }
                },
                St::GetString => {
                    if c == ';' && *pos >= 2 && !is_single_symbol(s, *pos - 2) {
                        state = St::Stop;
                    } else {
                        sym.push(c);
                    }
                }
                St::GetTime => {
                    if c == ']' {
                        sym.push(c);
                        state = St::GetString;
                        symbol_type = BRACKET_FORMAT;
                    } else {
                        let cu = upper(&c.to_string()).chars().next().unwrap_or(c);
                        if cu == kh || cu == kmi || cu == ks {
                            if letter == c {
                                sym.push(c);
                                letter = ' ';
                            } else {
                                sym.retain(|x| x != '[');
                                sym.push(c);
                                state = St::GetPrefix;
                            }
                        } else {
                            sym.retain(|x| x != '[');
                            sym.push(c);
                            symbol_type = BRACKET_COLOR;
                            state = St::GetPrefix;
                        }
                    }
                }
                St::GetCon => match c {
                    '<' => {
                        state = St::Stop;
                        symbol_type = BRACKET_ERROR;
                    }
                    '>' => {
                        state = St::Stop;
                        if letter == '<' {
                            sym.push(c);
                            letter = ' ';
                            symbol_type = LimitOp::Ne as i16;
                        } else {
                            symbol_type = BRACKET_ERROR;
                        }
                    }
                    '=' => {
                        if letter == '<' {
                            sym.push(c);
                            letter = ' ';
                            symbol_type = LimitOp::Le as i16;
                        } else if letter == '>' {
                            sym.push(c);
                            letter = ' ';
                            symbol_type = LimitOp::Ge as i16;
                        } else {
                            state = St::Stop;
                            symbol_type = BRACKET_ERROR;
                        }
                    }
                    ' ' => {
                        s.remove(*pos - 1);
                        *pos -= 1;
                    }
                    _ => {
                        state = St::Stop;
                        *pos -= 1;
                    }
                },
                St::GetPrefix => {
                    if c == ']' {
                        state = St::Stop;
                    } else {
                        sym.push(c);
                    }
                }
                St::Stop => {}
            }
        }
        symbol_type
    }

    /// The format code as AOO rewrites it (`GetFormatstring`).
    pub fn code(&self) -> &str {
        &self.code
    }

    /// The format type (`NUMBERFORMAT_*` bits).
    pub fn format_type(&self) -> i16 {
        self.typ
    }

    /// The language the format is in.
    pub fn language(&self) -> u16 {
        self.lang
    }

    /// Whether this is the locale's default format of its type (`IsStandard`).
    pub fn is_standard(&self) -> bool {
        self.standard
    }

    /// Marks the format as one of the locale's standard formats (`SetStandard`), as the
    /// formatter does for the General format.
    pub fn set_standard(&mut self) {
        self.standard = true;
    }

    /// Sets the type, as the formatter does for its built-in Boolean and Text formats.
    pub fn set_type(&mut self, typ: i16) {
        self.typ = typ;
    }

    /// `IsTextFormat`.
    pub fn is_text_format(&self) -> bool {
        self.typ & NUMBERFORMAT_TEXT != 0
    }

    /// `HasTextFormat`: a fourth subformat for text.
    pub fn has_text_format(&self) -> bool {
        self.num_for[3].count() > 0 || self.num_for[3].info.scanned_type == NUMBERFORMAT_TEXT
    }

    /// `GetNumForString`: a symbol of subformat `nf`, the last one for `pos` `u16::MAX`. With
    /// `string`, the first string or currency symbol from `pos` on (backwards from the end for
    /// the last).
    pub(crate) fn num_for_string(&self, nf: usize, pos: u16, string: bool) -> Option<&str> {
        let is_str = |t: i16| t == SYM_STRING || t == SYM_CURRENCY;
        let info = &self.num_for.get(nf)?.info;
        let n = info.types.len();
        if n == 0 {
            return None;
        }
        let mut p;
        if pos == u16::MAX {
            p = n - 1;
            if string {
                while p > 0 && !is_str(info.types[p]) {
                    p -= 1;
                }
                if !is_str(info.types[p]) {
                    return None;
                }
            }
        } else {
            p = usize::from(pos);
            if p > n - 1 {
                return None;
            }
            if string {
                while p < n && !is_str(info.types[p]) {
                    p += 1;
                }
                if p >= n {
                    return None;
                }
            }
        }
        Some(&info.strs[p])
    }

    /// `ImpGetNumForStringElementCount`: the strings and separators of a subformat.
    fn num_for_string_element_count(&self, nf: usize) -> usize {
        self.num_for[nf]
            .info
            .types
            .iter()
            .filter(|&&t| {
                matches!(
                    t,
                    SYM_STRING | SYM_CURRENCY | SYM_DATESEP | SYM_TIMESEP | SYM_TIME100SECSEP | SYM_PERCENT
                )
            })
            .count()
    }

    /// `IsNumForStringElementCountEqual`: whether input with `all` parts, `nums` of them
    /// numbers, has as many strings as subformat `nf`.
    pub(crate) fn num_for_string_element_count_equal(&self, nf: usize, all: usize, nums: usize) -> bool {
        if nf < 4 {
            let cnt = self.num_for[nf].count();
            if all == cnt {
                return true;
            }
            if all < cnt {
                return self.num_for_string_element_count(nf) == all - nums;
            }
        }
        false
    }

    /// `IsNegativeRealNegative`: whether the second subformat is for negative numbers rather
    /// than for another condition.
    pub(crate) fn negative_real_negative(&self) -> bool {
        self.is_negative_real_negative()
    }

    /// `IsNegativeWithoutSign`: a negative subformat that shows no minus sign.
    pub(crate) fn negative_without_sign(&self) -> bool {
        if self.is_negative_real_negative()
            && let Some(s) = self.num_for_string(1, 0, true)
        {
            return !has_string_negative_sign(s);
        }
        false
    }

    /// `GetNewCurrencySymbol`: the first `[$…]` currency symbol of any subformat.
    pub(crate) fn new_currency_symbol(&self) -> Option<&str> {
        self.num_for.iter().find_map(|nf| {
            let i = nf.info.types.iter().position(|&t| t == SYM_CURRENCY)?;
            Some(nf.info.strs[i].as_str())
        })
    }

    /// `GetDateOrder`: the order of day, month and year in a date format's first subformat,
    /// the locale's for any other format.
    pub fn date_order(&self) -> DateOrder {
        if self.typ & NUMBERFORMAT_DATE == NUMBERFORMAT_DATE {
            for &t in &self.num_for[0].info.types {
                match t {
                    NF_KEY_D | NF_KEY_DD => return DateOrder::Dmy,
                    NF_KEY_M | NF_KEY_MM | NF_KEY_MMM | NF_KEY_MMMM | NF_KEY_MMMMM => return DateOrder::Mdy,
                    NF_KEY_YY | NF_KEY_YYYY | NF_KEY_EC | NF_KEY_EEC | NF_KEY_R | NF_KEY_RR => {
                        return DateOrder::Ymd;
                    }
                    _ => {}
                }
            }
        }
        DateOrder::of_locale(self.loc)
    }

    /// `GetExactDateOrder`: the first three of `D`, `M` and `Y` in a date format's first
    /// subformat, one byte each, the first highest; 0 for other formats.
    pub fn exact_date_order(&self) -> u32 {
        let mut ret = 0u32;
        if self.typ & NUMBERFORMAT_DATE != NUMBERFORMAT_DATE {
            return ret;
        }
        let mut shift = 0;
        for &t in &self.num_for[0].info.types {
            if shift >= 3 {
                break;
            }
            let c = match t {
                NF_KEY_D | NF_KEY_DD => b'D',
                NF_KEY_M | NF_KEY_MM | NF_KEY_MMM | NF_KEY_MMMM | NF_KEY_MMMMM => b'M',
                NF_KEY_YY | NF_KEY_YYYY | NF_KEY_EC | NF_KEY_EEC | NF_KEY_R | NF_KEY_RR => b'Y',
                _ => continue,
            };
            ret = (ret << 8) | u32::from(c);
            shift += 1;
        }
        ret
    }

    fn dec_sep(&self) -> char {
        self.loc.decimal_sep.chars().next().unwrap_or('.')
    }

    fn transliterate(&self, s: &str, nn: &NatNum) -> String {
        if !nn.is_complete() {
            return s.to_string();
        }
        let (lang, country) = localedata::iso_names(nn.lang).unwrap_or(("en", "US"));
        let l = localedata::locale_for_id(nn.lang);
        natnum::native_number_string(
            s,
            lang,
            country,
            u16::from(nn.natnum()),
            l.decimal_sep.chars().next().unwrap_or('.'),
            l.thousand_sep.chars().next().unwrap_or(','),
        )
    }

    fn int_to_string(&self, ix: usize, val: i32, min_digits: usize) -> String {
        let nn = &self.num_for[ix].natnum;
        if min_digits == 0 && !nn.is_complete() {
            return val.to_string();
        }
        let v = val.to_string();
        let s = if min_digits == 2 {
            if (0..10).contains(&val) {
                format!("0{val}")
            } else {
                v
            }
        } else if v.len() >= min_digits {
            v
        } else {
            format!("{}{}", "0".repeat(min_digits - v.len()), v)
        };
        self.transliterate(&s, nn)
    }

    /// `ImpGetOutputStandard`.
    fn output_standard(&self, v: f64, std_prec: u16) -> String {
        if v.abs() > 1.0e15 {
            let prec = std_prec.min(14);
            math::double_to_string(
                v,
                StringFormat::E,
                i32::from(prec),
                self.dec_sep(),
                None,
                None,
                false,
            )
        } else {
            self.output_std_to_precision(v, std_prec)
        }
    }

    /// `ImpGetOutputStdToPrecision`.
    fn output_std_to_precision(&self, v: f64, prec: u16) -> String {
        let prec = prec.min(UPPER_PRECISION);
        let mut s = math::double_to_string(
            v,
            StringFormat::F,
            i32::from(prec),
            self.dec_sep(),
            None,
            None,
            true,
        );
        if s.starts_with('-') && s[1..].chars().all(|c| c == '0') {
            s.remove(0);
        }
        self.transliterate(&s, &self.num_for[0].natnum)
    }

    fn is_negative_real_negative(&self) -> bool {
        use LimitOp::*;
        self.limit1 == 0.0
            && self.limit2 == 0.0
            && matches!((self.op1, self.op2), (Ge, No) | (Gt, Lt) | (No, No))
    }

    fn is_negative_real_negative2(&self) -> bool {
        use LimitOp::*;
        self.limit1 == 0.0
            && self.limit2 == 0.0
            && matches!(
                (self.op2, self.op1),
                (Gt, Lt) | (Eq, Lt) | (Ge, Lt) | (No, Lt) | (No, Le) | (Gt, Le)
            )
    }

    /// `GetOutputString` for a string: the text a string cell shows, or `None` when the
    /// format has no text subformat and the string shows as it is.
    pub fn output_text(&self, text: &str) -> Option<Output> {
        let ix = if self.typ & NUMBERFORMAT_TEXT != 0 {
            0
        } else if self.num_for[3].count() > 0 {
            3
        } else {
            return None;
        };
        let nf = &self.num_for[ix];
        let mut out: Vec<char> = Vec::new();
        if nf.info.scanned_type == NUMBERFORMAT_TEXT {
            for (i, t) in nf.info.types.iter().enumerate() {
                let st = &nf.info.strs[i];
                match *t {
                    SYM_STAR => {}
                    SYM_BLANK => {
                        let l = out.len();
                        insert_blanks(&mut out, l, char_at(st, 1));
                    }
                    NF_KEY_GENERAL | SYM_DEL => out.extend(text.chars()),
                    _ => out.extend(st.chars()),
                }
            }
        }
        Some(Output {
            text: out.into_iter().collect(),
            color: nf.color,
        })
    }

    /// `GetOutputString` for a number, with the General format's precision unlimited.
    pub fn output(&self, v: f64) -> Output {
        self.output_prec(v, UNLIMITED_PRECISION)
    }

    /// `GetOutputString` for a number, with the formatter's standard precision `std_prec`
    /// (`SvNumberFormatter::ChangeStandardPrec`).
    pub fn output_prec(&self, v: f64, std_prec: u16) -> Output {
        let old = STD_PREC.replace(std_prec);
        let (text, color) = self.output_impl(v, std_prec);
        STD_PREC.set(old);
        Output { text, color }
    }

    fn output_impl(&self, mut v: f64, std_prec: u16) -> (String, Option<u32>) {
        if self.typ & NUMBERFORMAT_LOGICAL != 0 {
            let t = if v != 0.0 { &self.true_str } else { &self.false_str };
            return (t.clone(), None);
        }
        if self.typ & NUMBERFORMAT_TEXT != 0 {
            return (self.output_standard(v, std_prec), None);
        }
        if self.standard {
            match self.typ {
                NUMBERFORMAT_NUMBER if std_prec == UNLIMITED_PRECISION => {
                    let sign = v.is_sign_negative();
                    if sign {
                        v = -v;
                    }
                    let mut out = self.output_std_to_precision(v, 10);
                    if v < EXP_LOWER_BOUND {
                        if out.is_empty() {
                            return (out, None);
                        }
                        if clen(&out) > 11 || (out == "0" && v != 0.0) {
                            let prec = std_prec.min(14);
                            out = math::double_to_string(
                                v,
                                StringFormat::E,
                                i32::from(prec),
                                self.dec_sep(),
                                None,
                                None,
                                true,
                            );
                        }
                    }
                    if sign {
                        out.insert(0, '-');
                    }
                    return (out, None);
                }
                NUMBERFORMAT_NUMBER => return (self.output_standard(v, std_prec), None),
                NUMBERFORMAT_DATE => return (self.date_output(v, 0), None),
                NUMBERFORMAT_TIME => return (self.time_output(v, 0), None),
                NUMBERFORMAT_DATETIME => return (self.date_time_output(v, 0), None),
                _ => {}
            }
        }
        let ix = match check_condition(v, self.limit1, self.op1) {
            -1 | 1 => 0,
            _ => match check_condition(v, self.limit2, self.op2) {
                -1 | 1 => 1,
                _ => 2,
            },
        };
        if ix == 1 && self.is_negative_real_negative() && v < 0.0 {
            v = -v;
        }
        if ix == 0 && self.is_negative_real_negative2() && v < 0.0 {
            v = -v;
        }
        let nf = &self.num_for[ix];
        let color = nf.color;
        let info = &nf.info;
        let anz = nf.count();
        if anz == 0 && info.scanned_type == NUMBERFORMAT_UNDEFINED {
            return (String::new(), color);
        } else if anz == 0 {
            return (self.output_standard(v, std_prec), color);
        }
        let text = match info.scanned_type {
            NUMBERFORMAT_TEXT | NUMBERFORMAT_DEFINED => {
                let mut out: Vec<char> = Vec::new();
                for i in 0..anz {
                    let st = &info.strs[i];
                    match info.types[i] {
                        SYM_BLANK => {
                            let l = out.len();
                            insert_blanks(&mut out, l, char_at(st, 1));
                        }
                        SYM_STRING | SYM_CURRENCY => out.extend(st.chars()),
                        SYM_THSEP if info.n_thousand == 0 => out.extend(st.chars()),
                        _ => {}
                    }
                }
                out.into_iter().collect()
            }
            NUMBERFORMAT_DATE => self.date_output(v, ix),
            NUMBERFORMAT_TIME => self.time_output(v, ix),
            NUMBERFORMAT_DATETIME => self.date_time_output(v, ix),
            NUMBERFORMAT_NUMBER | NUMBERFORMAT_PERCENT | NUMBERFORMAT_CURRENCY => self.number_output(v, ix),
            NUMBERFORMAT_FRACTION => self.fraction_output(v, ix),
            NUMBERFORMAT_SCIENTIFIC => self.scientific_output(v, ix),
            _ => String::new(),
        };
        (text, color)
    }

    fn fraction_output(&self, mut v: f64, ix: usize) -> String {
        let nf = &self.num_for[ix];
        let info = &nf.info;
        let anz = nf.count();
        let mut sign = false;
        if v < 0.0 {
            if ix == 0 {
                sign = true;
            }
            v = -v;
        }
        let mut f_num = v.floor();
        v -= f_num;
        if f_num > D_MAX_U_LONG || info.cnt_exp > 9 {
            return ERROR_STRING.into();
        }
        if info.cnt_exp == 0 {
            return String::new();
        }
        let basis = 10f64.powi(i32::from(info.cnt_exp)).floor() as u64 - 1;
        let (mut n_frac, n_div);
        if info.cnt_exp <= MAX_FRACTION_PREC {
            let upper_half = if v > 0.5 {
                v -= (v - 0.5) * 2.0;
                true
            } else {
                false
            };
            let mut x0 = (v * basis as f64).floor() as u64;
            let (mut y0, mut x1, mut y1);
            if x0 == 0 {
                y0 = 1;
                x1 = 1;
                y1 = basis;
            } else if x0 == (basis - 1) / 2 {
                y0 = basis;
                x1 = 1;
                y1 = 2;
            } else if x0 == 1 {
                y0 = basis;
                x1 = 1;
                y1 = basis - 1;
            } else {
                y0 = basis;
                x1 = x0;
                y1 = basis - 1;
                let f_ug = x0 as f64 / y0 as f64;
                let mut f_og = x1 as f64 / y1 as f64;
                let g = gcd(y0, x0);
                x0 /= g;
                y0 /= g;
                let mut x2 = 0;
                let mut y2 = 0;
                let mut stop = false;
                while !stop {
                    let mut f_test = x1 as f64 / y1 as f64;
                    while !stop {
                        while f_test > f_og {
                            x1 -= 1;
                            f_test = x1 as f64 / y1 as f64;
                        }
                        while f_test < f_ug && y1 > 1 {
                            y1 -= 1;
                            f_test = x1 as f64 / y1 as f64;
                        }
                        if f_test <= f_og {
                            f_og = f_test;
                            stop = true;
                        } else if y1 == 1 {
                            stop = true;
                        }
                    }
                    let g = gcd(y1, x1);
                    x2 = x1 / g;
                    y2 = y1 / g;
                    if x2.wrapping_mul(y0).wrapping_sub(x0.wrapping_mul(y2)) == 1 || y1 <= 1 {
                        stop = true;
                    } else {
                        y1 -= 1;
                        stop = false;
                    }
                }
                x1 = x2;
                y1 = y2;
            }
            let mut flow = x0 as f64 / y0 as f64;
            let mut fup = x1 as f64 / y1 as f64;
            while v > fup {
                let k = (y0 + basis) / y1;
                let x2 = (k * x1).wrapping_sub(x0);
                let y2 = (k * y1).wrapping_sub(y0);
                x0 = x1;
                y0 = y1;
                x1 = x2;
                y1 = y2;
                flow = fup;
                fup = x1 as f64 / y1 as f64;
            }
            let (f, d) = if v - flow < fup - v { (x0, y0) } else { (x1, y1) };
            n_frac = f;
            if upper_half {
                if n_frac == 0 && d == 1 {
                    f_num += 1.0;
                } else {
                    n_frac = d - n_frac;
                }
            }
            n_div = d;
        } else {
            let mut div: u64 = 10_000_000;
            n_frac = (0.5 + v * 10_000_000.0).floor() as u64;
            let g = gcd(div, n_frac);
            if g > 1 {
                div /= g;
                n_frac /= g;
            }
            if div > basis {
                let g = gcd_round(div, n_frac);
                if g > 1 {
                    div /= g;
                    n_frac /= g;
                }
            }
            if div > basis {
                div = basis;
                n_frac = (0.5 + v * 10f64.powi(i32::from(info.cnt_exp))).floor() as u64;
                let g = gcd_round(div, n_frac);
                if g > 1 {
                    div /= g;
                    n_frac /= g;
                }
            }
            n_div = div;
        }
        let mut s_str: Vec<char>;
        if info.cnt_pre == 0 {
            let num1 = f_num * n_div as f64 + n_frac as f64;
            if num1 > D_MAX_U_LONG {
                return ERROR_STRING.into();
            }
            n_frac = num1.floor() as u64;
            s_str = Vec::new();
        } else if f_num == 0.0 && n_frac != 0 {
            s_str = Vec::new();
        } else {
            s_str = self
                .transliterate(&format!("{f_num:.0}"), &nf.natnum)
                .chars()
                .collect();
        }
        let (mut s_frac, mut s_div): (Vec<char>, Vec<char>) = if info.cnt_pre > 0 && n_frac == 0 {
            (Vec::new(), Vec::new())
        } else {
            (
                self.int_to_string(ix, n_frac as i32, 0).chars().collect(),
                self.int_to_string(ix, n_div as i32, 0).chars().collect(),
            )
        };
        let mut j = anz as isize - 1;
        let mut k = 0usize;
        self.number_fill(&mut s_div, v, &mut k, &mut j, ix, SYM_FRAC);
        let mut cont = true;
        if info.types[j as usize] == SYM_FRAC {
            if info.cnt_pre > 0 && n_frac == 0 {
                s_div.insert(0, ' ');
            } else {
                s_div.insert(0, char_at(&info.strs[j as usize], 0));
            }
            if j > 0 {
                j -= 1;
            } else {
                cont = false;
            }
        }
        if !cont {
            s_frac.clear();
        } else {
            self.number_fill(&mut s_frac, v, &mut k, &mut j, ix, SYM_FRACBLANK);
            if info.types[j as usize] == SYM_FRACBLANK {
                ins(&mut s_frac, 0, &info.strs[j as usize]);
                if j > 0 {
                    j -= 1;
                } else {
                    cont = false;
                }
            }
        }
        if !cont {
            s_str.clear();
        } else {
            let k = s_str.len();
            self.number_fill_with_thousands(&mut s_str, v, k, j, ix, info.cnt_pre);
        }
        let mut out: Vec<char> = Vec::new();
        if sign && !(n_frac == 0 && f_num == 0.0) {
            out.push('-');
        }
        out.extend(s_str);
        out.extend(s_frac);
        out.extend(s_div);
        out.into_iter().collect()
    }

    fn scientific_output(&self, mut v: f64, ix: usize) -> String {
        let nf = &self.num_for[ix];
        let info = &nf.info;
        let mut sign = false;
        if v < 0.0 {
            if ix == 0 {
                sign = true;
            }
            v = -v;
        }
        let digits = i32::from(info.cnt_pre) + i32::from(info.cnt_post) - 1;
        let full = math::double_to_string(v, StringFormat::E, digits, '.', None, None, false);
        let mut s_str: Vec<char> = full.chars().collect();
        let mut exp_str: Vec<char> = Vec::new();
        let mut exp_sign = 1;
        if let Some(ex_pos) = s_str.iter().position(|&c| c == 'E') {
            let mut start = ex_pos + 1;
            match s_str.get(start) {
                Some('-') => {
                    exp_sign = -1;
                    start += 1;
                }
                Some('+') => start += 1,
                _ => {}
            }
            exp_str = s_str[start..].to_vec();
            s_str.truncate(ex_pos);
            s_str.retain(|&c| c != '.');
            if info.cnt_pre != 1 {
                let mut n: i64 = to_i32(&exp_str) as i64 * exp_sign;
                n -= i64::from(info.cnt_pre) - 1;
                if n < 0 {
                    exp_sign = -1;
                    n = -n;
                } else {
                    exp_sign = 1;
                }
                exp_str = n.to_string().chars().collect();
            }
        }
        let mut j = nf.count() as isize - 1;
        let mut k = 0usize;
        self.number_fill(&mut exp_str, v, &mut k, &mut j, ix, SYM_EXP);
        let mut zeros = 0;
        while zeros < k && exp_str.get(zeros) == Some(&'0') {
            zeros += 1;
        }
        exp_str.drain(..zeros);
        let mut cont = true;
        if info.types[j as usize] == SYM_EXP {
            let st: Vec<char> = info.strs[j as usize].chars().collect();
            if exp_sign == -1 {
                exp_str.insert(0, '-');
            } else if st.len() > 1 && st[1] == '+' {
                exp_str.insert(0, '+');
            }
            exp_str.insert(0, st.first().copied().unwrap_or('E'));
            if j > 0 {
                j -= 1;
            } else {
                cont = false;
            }
        }
        if !cont {
            s_str.clear();
        } else {
            let k = s_str.len();
            self.number_fill_with_thousands(&mut s_str, v, k, j, ix, info.cnt_pre + info.cnt_post);
        }
        if sign {
            s_str.insert(0, '-');
        }
        s_str.extend(exp_str);
        s_str.into_iter().collect()
    }

    /// `ImpGetNumberOutput`: number, percent and currency subformats.
    fn number_output(&self, mut v: f64, ix: usize) -> String {
        let nf = &self.num_for[ix];
        let info = &nf.info;
        let mut sign;
        if v < 0.0 {
            sign = ix == 0;
            v = -v;
        } else {
            sign = false;
            if v.is_sign_negative() {
                v = -v;
            }
        }
        if info.scanned_type == NUMBERFORMAT_PERCENT {
            if v < D_MAX_D_BY_100 {
                v *= 100.0;
            } else {
                return ERROR_STRING.into();
            }
        }
        let mut s_str: Vec<char> = Vec::new();
        let mut integer = false;
        if info.n_thousand != FLAG_STANDARD_IN_FORMAT {
            for _ in 0..info.n_thousand {
                if v > D_MIN_M_BY_1000 {
                    v /= 1000.0;
                } else {
                    v = 0.0;
                }
            }
            let prec_exp = if v > 0.0 { get_prec_exp(v) } else { 0 };
            let cnt_post = i64::from(info.cnt_post);
            if info.cnt_post > 0 {
                let mut s = if cnt_post + prec_exp > 15 && prec_exp < 15 {
                    let mut s = to_f(v, (15 - prec_exp) as i32, '.');
                    for _ in (15 - prec_exp)..cnt_post {
                        s.push('0');
                    }
                    s
                } else {
                    to_f(v, info.cnt_post as i32, '.')
                };
                let lead = s.chars().take_while(|&c| c == '0').count();
                s.drain(..lead);
                s_str = s.chars().collect();
            } else if v == 0.0 {
                // keep empty; number_fill_with_thousands does the rest
            } else {
                let s = to_f(v, 0, '.');
                s_str = s.trim_start_matches('0').chars().collect();
            }
            if let Some(point) = s_str.iter().position(|&c| c == '.') {
                if s_str[point + 1..].iter().all(|&c| c == '0') {
                    integer = true;
                }
                s_str.remove(point);
            }
            if sign && (s_str.is_empty() || s_str.iter().all(|&c| c == '0')) {
                sign = false;
            }
        }
        let mut k = s_str.len();
        let mut j = nf.count() as isize - 1;
        if info.cnt_post > 0 {
            let mut trailing = true;
            let mut filled = false;
            while j > 0 {
                let t = info.types[j as usize];
                if t == SYM_DECSEP {
                    break;
                }
                let st = &info.strs[j as usize];
                match t {
                    SYM_BLANK => {
                        insert_blanks(&mut s_str, k, char_at(st, 1));
                    }
                    SYM_STRING | SYM_CURRENCY | SYM_PERCENT => ins(&mut s_str, k, st),
                    SYM_THSEP => {
                        if info.n_thousand == 0 {
                            ins(&mut s_str, k, st);
                        }
                    }
                    SYM_DIGIT => {
                        for c in st.chars().rev() {
                            k = k.wrapping_sub(1);
                            if s_str.get(k) != Some(&'0') {
                                trailing = false;
                            }
                            if trailing {
                                if c == '0' {
                                    filled = true;
                                } else if c == '-' {
                                    if integer && let Some(x) = s_str.get_mut(k) {
                                        *x = '-';
                                    }
                                    filled = true;
                                } else if c == '?' {
                                    if let Some(x) = s_str.get_mut(k) {
                                        *x = ' ';
                                    }
                                    filled = true;
                                } else if !filled && k < s_str.len() {
                                    s_str.remove(k);
                                }
                            }
                        }
                    }
                    NF_KEY_CCC => ins(&mut s_str, k, &self.cur_abbrev),
                    NF_KEY_GENERAL => {
                        let num = self.output_standard(v, STD_PREC.get());
                        ins(&mut s_str, k, num.trim_start_matches('-'));
                    }
                    _ => {}
                }
                j -= 1;
            }
        }
        self.number_fill_with_thousands(&mut s_str, v, k, j, ix, info.cnt_pre);
        if info.cnt_post > 0 {
            let dec: Vec<char> = self.loc.decimal_sep.chars().collect();
            let n = dec.len();
            if s_str.len() > n && s_str[s_str.len() - n..] == dec[..] {
                s_str.truncate(s_str.len() - n);
            }
        }
        if sign {
            s_str.insert(0, '-');
        }
        let s: String = s_str.into_iter().collect();
        self.transliterate(&s, &nf.natnum)
    }

    /// `ImpNumberFillWithThousands`.
    fn number_fill_with_thousands(
        &self,
        s_str: &mut Vec<char>,
        v: f64,
        mut k: usize,
        mut j: isize,
        ix: usize,
        dig_cnt: u16,
    ) {
        let nf = &self.num_for[ix];
        let info = &nf.info;
        let anz = nf.count() as isize;
        let mut leading = 0usize;
        let mut digit_count = 0usize;
        let mut stop = false;
        let mut do_thousands = info.n_thousand == 0;
        let groups = self.loc.digit_grouping();
        let mut grouping = DigitGroupingIterator::new(groups);
        while !stop && j >= 0 {
            if j == 0 {
                stop = true;
            }
            let ju = j as usize;
            let st = &info.strs[ju];
            match info.types[ju] {
                SYM_DECSEP | SYM_STRING | SYM_CURRENCY | SYM_PERCENT => {
                    if info.types[ju] == SYM_DECSEP {
                        grouping.reset();
                    }
                    ins(s_str, k, st);
                    if k == 0 {
                        leading += clen(st);
                    }
                }
                SYM_BLANK => {
                    insert_blanks(s_str, k, char_at(st, 1));
                }
                SYM_THSEP => {
                    if !do_thousands && j < anz - 1 {
                        do_thousands = j == 0
                            || (info.types[ju - 1] != SYM_DIGIT && info.types[ju - 1] != SYM_THSEP)
                            || info.types[ju + 1] == SYM_DIGIT;
                    }
                    if do_thousands {
                        if k > 0 {
                            ins(s_str, k, st);
                        } else if digit_count < usize::from(dig_cnt) {
                            let leader = if j > 0 && info.types[ju - 1] == SYM_DIGIT {
                                info.strs[ju - 1].chars().last().unwrap_or('\0')
                            } else {
                                '\0'
                            };
                            match leader {
                                '#' => {}
                                '?' => s_str.insert(k, ' '),
                                _ => ins(s_str, k, st),
                            }
                        }
                        grouping.advance();
                    }
                }
                SYM_DIGIT => {
                    for c in st.chars().rev() {
                        digit_count += 1;
                        if k > 0 {
                            k -= 1;
                        } else {
                            match c {
                                '0' => s_str.insert(0, '0'),
                                '?' => s_str.insert(0, ' '),
                                _ => {}
                            }
                        }
                        if digit_count == usize::from(dig_cnt) && k > 0 {
                            self.digit_fill(s_str, 0, &mut k, ix, &mut digit_count, &mut grouping);
                        }
                    }
                }
                NF_KEY_CCC => ins(s_str, k, &self.cur_abbrev),
                NF_KEY_GENERAL => {
                    let num = self.output_standard(v, STD_PREC.get());
                    ins(s_str, k, num.trim_start_matches('-'));
                }
                _ => {}
            }
            j -= 1;
        }
        k += leading;
        if k > leading {
            self.digit_fill(s_str, leading, &mut k, ix, &mut digit_count, &mut grouping);
        }
    }

    /// `ImpDigitFill`.
    fn digit_fill(
        &self,
        s_str: &mut Vec<char>,
        start: usize,
        k: &mut usize,
        ix: usize,
        digit_count: &mut usize,
        grouping: &mut DigitGroupingIterator<'_>,
    ) {
        if self.num_for[ix].info.thousand {
            while *k > start {
                if *digit_count == grouping.pos() {
                    ins(s_str, *k, self.loc.thousand_sep);
                    grouping.advance();
                }
                *digit_count += 1;
                *k -= 1;
            }
        } else {
            *k = start;
        }
    }

    /// `ImpNumberFill`: fills `s_str` backwards from symbol `j` until a symbol of type `stop`.
    fn number_fill(&self, s_str: &mut Vec<char>, v: f64, k: &mut usize, j: &mut isize, ix: usize, stop: i16) {
        let nf = &self.num_for[ix];
        let info = &nf.info;
        let anz = nf.count() as isize;
        *k = s_str.len();
        let mut do_thousands = info.n_thousand == 0;
        while *j > 0 {
            let ju = *j as usize;
            let t = info.types[ju];
            if t == stop {
                break;
            }
            let st = &info.strs[ju];
            match t {
                SYM_STAR => {}
                SYM_BLANK => *k = insert_blanks(s_str, *k, char_at(st, 1)),
                SYM_THSEP => {
                    if !do_thousands && *j < anz - 1 {
                        do_thousands = (info.types[ju - 1] != SYM_DIGIT && info.types[ju - 1] != SYM_THSEP)
                            || info.types[ju + 1] == SYM_DIGIT;
                    }
                    if do_thousands && *k > 0 {
                        ins(s_str, *k, st);
                    }
                }
                SYM_DIGIT => {
                    for c in st.chars().rev() {
                        if *k > 0 {
                            *k -= 1;
                        } else {
                            match c {
                                '0' => s_str.insert(0, '0'),
                                '?' => s_str.insert(0, ' '),
                                _ => {}
                            }
                        }
                    }
                }
                NF_KEY_CCC => ins(s_str, *k, &self.cur_abbrev),
                NF_KEY_GENERAL => {
                    let num = self.output_standard(v, STD_PREC.get());
                    ins(s_str, *k, num.trim_start_matches('-'));
                }
                _ => ins(s_str, *k, st),
            }
            *j -= 1;
        }
    }

    /// Splits seconds into hours, minutes and seconds as a time subformat shows them.
    fn hms(info: &FormatInfo, seconds: u64) -> (u64, u64, u64) {
        if !info.thousand {
            ((seconds / 3600) % 24, (seconds % 3600) / 60, seconds % 60)
        } else {
            match info.n_thousand {
                3 => (0, 0, seconds),
                2 => (0, seconds / 60, seconds % 60),
                1 => (seconds / 3600, (seconds % 3600) / 60, seconds % 60),
                _ => (0, 0, 0),
            }
        }
    }

    fn sec_fraction(&self, f_time: f64, seconds: u64, cnt_post: usize, nn: &NatNum) -> Vec<char> {
        let s = to_f(f_time - seconds as f64, cnt_post as i32, '.');
        let s = s.trim_start_matches('0');
        let s = s.strip_prefix('.').unwrap_or(s);
        // EraseLeadingChars('.') removes every leading '.', of which there is at most one.
        self.transliterate(s, nn).chars().collect()
    }

    /// `ImpGetTimeOutput`.
    fn time_output(&self, mut v: f64, ix: usize) -> String {
        let nf = &self.num_for[ix];
        let info = &nf.info;
        let mut sign = false;
        if v < 0.0 {
            v = -v;
            if ix == 0 {
                sign = true;
            }
        }
        if info.thousand {
            if v > 1.0e10 {
                return ERROR_STRING.into();
            }
        } else {
            v -= v.floor();
        }
        let cnt_post = usize::from(info.cnt_post);
        if sign && !info.thousand {
            v = 1.0 - v;
        }
        let mut f_time = v * 86400.0;
        f_time = math::round(f_time, cnt_post as i32, RoundingMode::Corrected);
        if sign && f_time == 0.0 {
            sign = false;
        }
        if f_time.floor() > D_MAX_U_LONG {
            return ERROR_STRING.into();
        }
        let seconds = f_time.floor() as u64;
        let sec_str = self.sec_fraction(f_time, seconds, cnt_post, &nf.natnum);
        let (hour, min, sec) = Self::hms(info, seconds);
        let mut out = String::new();
        self.append_time_fields(&mut out, ix, hour, min, sec, &sec_str, cnt_post, None);
        if sign && info.thousand {
            out.insert(0, '-');
        }
        out
    }

    /// The time part of the time and date-time loops; date keywords go to `date`.
    #[allow(clippy::too_many_arguments)]
    fn append_time_fields(
        &self,
        out: &mut String,
        ix: usize,
        mut hour: u64,
        min: u64,
        sec: u64,
        sec_str: &[char],
        cnt_post: usize,
        mut date: Option<&mut DateState>,
    ) {
        let nf = &self.num_for[ix];
        let info = &nf.info;
        let mut am_pm = ' ';
        if info.cnt_exp > 0 {
            if hour == 0 {
                hour = 12;
                am_pm = 'a';
            } else if hour < 12 {
                am_pm = 'a';
            } else {
                am_pm = 'p';
                if hour > 12 {
                    hour -= 12;
                }
            }
        }
        let mut sec_pos = 0;
        for i in 0..nf.count() {
            let st = &info.strs[i];
            match info.types[i] {
                SYM_STAR => {}
                SYM_CALENDAR => {
                    if let Some(d) = date.as_deref_mut() {
                        d.load_named(st);
                    }
                }
                SYM_BLANK => {
                    let mut v: Vec<char> = out.chars().collect();
                    let l = v.len();
                    insert_blanks(&mut v, l, char_at(st, 1));
                    *out = v.into_iter().collect();
                }
                SYM_STRING | SYM_CURRENCY | SYM_DATESEP | SYM_TIMESEP | SYM_TIME100SECSEP => out.push_str(st),
                SYM_DIGIT => {
                    let len = clen(st);
                    let mut n = 0;
                    while n < len && sec_pos < cnt_post {
                        if let Some(c) = sec_str.get(sec_pos) {
                            out.push(*c);
                        }
                        sec_pos += 1;
                        n += 1;
                    }
                }
                NF_KEY_AMPM => {
                    let (am, pm) = match date.as_deref() {
                        Some(d) => d.am_pm(),
                        None => (self.loc.am, self.loc.pm),
                    };
                    out.push_str(if am_pm == 'a' { am } else { pm })
                }
                NF_KEY_AP => out.push(if am_pm == 'a' { 'a' } else { 'p' }),
                NF_KEY_MI => out.push_str(&self.int_to_string(ix, min as i32, 0)),
                NF_KEY_MMI => out.push_str(&self.int_to_string(ix, min as i32, 2)),
                NF_KEY_H => out.push_str(&self.int_to_string(ix, hour as i32, 0)),
                NF_KEY_HH => out.push_str(&self.int_to_string(ix, hour as i32, 2)),
                NF_KEY_S => out.push_str(&self.int_to_string(ix, sec as i32, 0)),
                NF_KEY_SS => out.push_str(&self.int_to_string(ix, sec as i32, 2)),
                t => {
                    if let Some(d) = date.as_deref_mut() {
                        self.append_date_field(out, ix, t, d);
                    }
                }
            }
        }
    }

    /// `ImpGetDateOutput`.
    fn date_output(&self, v: f64, ix: usize) -> String {
        let mut d = DateState::new(v - NULL_DATE_TO_EPOCH, self.loc, &self.num_for[ix]);
        let nf = &self.num_for[ix];
        let info = &nf.info;
        let mut out = String::new();
        for i in 0..nf.count() {
            let st = &info.strs[i];
            match info.types[i] {
                SYM_STAR => {}
                SYM_CALENDAR => d.load_named(st),
                SYM_BLANK => {
                    let mut v: Vec<char> = out.chars().collect();
                    let l = v.len();
                    insert_blanks(&mut v, l, char_at(st, 1));
                    out = v.into_iter().collect();
                }
                SYM_STRING | SYM_CURRENCY | SYM_DATESEP | SYM_TIMESEP | SYM_TIME100SECSEP => out.push_str(st),
                t => self.append_date_field(&mut out, ix, t, &mut d),
            }
        }
        out
    }

    /// `ImpGetDateTimeOutput`.
    fn date_time_output(&self, v: f64, ix: usize) -> String {
        let nf = &self.num_for[ix];
        let info = &nf.info;
        let mut v = v - NULL_DATE_TO_EPOCH;
        let cnt_post = usize::from(info.cnt_post);
        let mut f_time = (v - v.floor()) * 86400.0;
        f_time = math::round(f_time, cnt_post as i32, RoundingMode::Corrected);
        if f_time >= 86400.0 {
            f_time -= 86400.0;
            v = (v + 0.5).floor() + f_time;
        }
        let mut d = DateState::new(v, self.loc, nf);
        let seconds = f_time.floor() as u64;
        let sec_str = self.sec_fraction(f_time, seconds, cnt_post, &nf.natnum);
        let (hour, min, sec) = Self::hms(info, seconds);
        let mut out = String::new();
        self.append_time_fields(&mut out, ix, hour, min, sec, &sec_str, cnt_post, Some(&mut d));
        out
    }

    /// One date keyword, as `ImpGetDateOutput` shows it.
    fn append_date_field(&self, out: &mut String, ix: usize, t: i16, d: &mut DateState) {
        let nat = u16::from(self.num_for[ix].natnum.natnum());
        // Day names and Gregorian years come from the Gregorian calendar even when another
        // one is in use for the era.
        let gregorian = |d: &mut DateState, code: DisplayCode| {
            if d.other {
                d.switch_to_gregorian();
            }
            let s = d.display(code, nat);
            if d.other {
                d.switch_to_other();
            }
            s
        };
        match t {
            NF_KEY_M => out.push_str(&d.display(DisplayCode::ShortMonth, nat)),
            NF_KEY_MM => out.push_str(&d.display(DisplayCode::LongMonth, nat)),
            NF_KEY_MMM => out.push_str(&d.display(DisplayCode::ShortMonthName, nat)),
            NF_KEY_MMMM => out.push_str(&d.display(DisplayCode::LongMonthName, nat)),
            NF_KEY_MMMMM => {
                if let Some(c) = d.display(DisplayCode::LongMonthName, nat).chars().next() {
                    out.push(c);
                }
            }
            NF_KEY_Q => out.push_str(&d.display(DisplayCode::ShortQuarter, nat)),
            NF_KEY_QQ => out.push_str(&d.display(DisplayCode::LongQuarter, nat)),
            NF_KEY_D => out.push_str(&d.display(DisplayCode::ShortDay, nat)),
            NF_KEY_DD => out.push_str(&d.display(DisplayCode::LongDay, nat)),
            NF_KEY_DDD => out.push_str(&gregorian(d, DisplayCode::ShortDayName)),
            NF_KEY_DDDD => out.push_str(&gregorian(d, DisplayCode::LongDayName)),
            NF_KEY_YY => out.push_str(&gregorian(d, DisplayCode::ShortYear)),
            NF_KEY_YYYY => out.push_str(&gregorian(d, DisplayCode::LongYear)),
            NF_KEY_EC => out.push_str(&d.display(DisplayCode::ShortYear, nat)),
            NF_KEY_EEC | NF_KEY_R => out.push_str(&d.display(DisplayCode::LongYear, nat)),
            NF_KEY_NN | NF_KEY_AAA => out.push_str(&d.display(DisplayCode::ShortDayName, nat)),
            NF_KEY_NNN | NF_KEY_AAAA => out.push_str(&d.display(DisplayCode::LongDayName, nat)),
            NF_KEY_NNNN => {
                out.push_str(&d.display(DisplayCode::LongDayName, nat));
                out.push_str(self.loc.long_date_day_of_week_sep);
            }
            NF_KEY_WW => out.push_str(&self.int_to_string(ix, i32::from(d.f.week_of_year), 0)),
            NF_KEY_G => {
                // ImpAppendEraG
                if d.cal.id == "gengou" {
                    out.push(match d.f.era {
                        1 => 'M',
                        2 => 'T',
                        3 => 'S',
                        4 => 'H',
                        _ => '?',
                    });
                } else {
                    out.push_str(&d.display(DisplayCode::ShortEra, nat));
                }
            }
            NF_KEY_GG => out.push_str(&d.display(DisplayCode::ShortEra, nat)),
            NF_KEY_GGG => out.push_str(&d.display(DisplayCode::LongEra, nat)),
            NF_KEY_RR => out.push_str(&d.display(DisplayCode::LongYearAndEra, nat)),
            _ => {}
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DisplayCode {
    ShortDay,
    LongDay,
    ShortDayName,
    LongDayName,
    ShortMonth,
    LongMonth,
    ShortMonthName,
    LongMonthName,
    ShortYear,
    LongYear,
    ShortEra,
    LongEra,
    ShortQuarter,
    LongQuarter,
    LongYearAndEra,
}

/// ICU's `MIN_MILLIS` and `MAX_MILLIS`.
const ICU_MIN_MILLIS: f64 = -184_303_902_528_000_000.0;
const ICU_MAX_MILLIS: f64 = 183_882_168_921_600_000.0;

/// `CalendarWrapper` as a date format drives it: the loaded calendar, the date, its fields,
/// and the switching `ImpGetDateOutput` does between Gregorian and the locale's other calendar.
struct DateState {
    loc: &'static LocaleData,
    cal: &'static localedata::Calendar,
    jdn: i64,
    f: calendar::Fields,
    /// `aOrgCalendar`: the calendar to restore, once a switch happened.
    org: Option<&'static str>,
    /// `bOtherCalendar`.
    other: bool,
}

impl DateState {
    /// `setLocalDateTime`, then the other-calendar switch and the Gregorian fallback. `days`
    /// counts from 1970-01-01.
    fn new(days: f64, loc: &'static LocaleData, nf: &NumFor) -> DateState {
        // ICU clamps the time to the range its calendar supports.
        let millis = (days * 86_400_000.0).clamp(ICU_MIN_MILLIS, ICU_MAX_MILLIS);
        let day = (millis / 86_400_000.0).floor() as i64;
        let jdn = day + calendar::NULL_DATE_JDN + NULL_DATE_TO_EPOCH as i64;
        let cal = loc.calendar();
        let mut d = DateState {
            loc,
            cal,
            jdn,
            f: Self::fields_of(cal, jdn),
            org: None,
            other: false,
        };
        d.other = d.is_other_calendar(nf);
        if d.other {
            d.switch_to_other();
        }
        if d.fall_back_to_gregorian() {
            d.other = false;
        }
        d
    }

    fn fields_of(cal: &localedata::Calendar, jdn: i64) -> calendar::Fields {
        calendar::fields(
            cal.id,
            jdn,
            calendar::day_index(cal.start_day_of_week),
            u32::from(cal.minimal_days_in_first_week),
        )
    }

    fn is_gregorian(&self) -> bool {
        self.cal.id == "gregorian"
    }

    fn load(&mut self, cal: &'static localedata::Calendar) {
        self.cal = cal;
        self.f = Self::fields_of(cal, self.jdn);
    }

    /// `ImpIsOtherCalendar`: a format with era years or `AAA` in a locale with a second
    /// calendar.
    fn is_other_calendar(&self, nf: &NumFor) -> bool {
        if !self.is_gregorian() {
            return false;
        }
        for &t in &nf.info.types[..nf.count()] {
            match t {
                SYM_CALENDAR => return false,
                NF_KEY_EC | NF_KEY_EEC | NF_KEY_R | NF_KEY_RR | NF_KEY_AAA | NF_KEY_AAAA => return true,
                _ => {}
            }
        }
        false
    }

    /// `SwitchToOtherCalendar`: the locale's first calendar that is not Gregorian.
    fn switch_to_other(&mut self) {
        if !self.is_gregorian() {
            return;
        }
        if let Some(c) = self.loc.calendars.iter().find(|c| c.id != "gregorian") {
            if self.org.is_none() {
                self.org = Some(self.cal.id);
            }
            self.load(c);
        }
    }

    /// `SwitchToGregorianCalendar`.
    fn switch_to_gregorian(&mut self) {
        if self.org.is_some()
            && !self.is_gregorian()
            && let Some(c) = self.loc.calendar_by_id("gregorian")
        {
            self.load(c);
        }
    }

    /// `ImpFallBackToGregorianCalendar`: a date before the calendar's first era shows in
    /// Gregorian.
    fn fall_back_to_gregorian(&mut self) -> bool {
        if self.is_gregorian() || self.f.era != 0 || self.cal.eras.first().map(|e| e.id) != Some("Dummy") {
            return false;
        }
        match self.org {
            None => self.org = Some(self.cal.id),
            Some("gregorian") => self.org = None,
            Some(_) => {}
        }
        if let Some(c) = self.loc.calendar_by_id("gregorian") {
            self.load(c);
        }
        true
    }

    /// `NF_SYMBOLTYPE_CALENDAR`: `[~name]` loads that calendar.
    fn load_named(&mut self, id: &str) {
        if self.org.is_none() {
            self.org = Some(self.cal.id);
        }
        if let Some(c) = self.loc.calendar_by_id(id) {
            self.load(c);
        }
        self.fall_back_to_gregorian();
    }

    /// AM and PM. `Calendar_hanja` asks for the locale "ja" with no country, which
    /// localedata doesn't have, so it gets the en-US fallback.
    fn am_pm(&self) -> (&'static str, &'static str) {
        if self.cal.id == "hanja" {
            let en = localedata::en_us();
            (en.am, en.pm)
        } else {
            (self.loc.am, self.loc.pm)
        }
    }

    /// `Calendar_gregorian::getDisplayString` with the overrides of the derived calendars.
    fn display(&self, code: DisplayCode, nat: u16) -> String {
        use DisplayCode::*;
        let (cal, f) = (self.cal, &self.f);
        let era_table = calendar::has_era_table(cal.id);
        // Calendar_jewish shows Hebrew numbers.
        let nat = if cal.id == "jewish" { 2 } else { nat };
        if cal.id == "jewish" && code == ShortYear {
            let v = (i32::from(f.year) % 1000).to_string();
            return self.native(&v, nat);
        }
        let buddhist = cal.id == "buddhist";
        match code {
            LongYearAndEra if buddhist => return self.display(LongYear, nat) + &self.display(LongEra, nat),
            LongYearAndEra => return self.display(LongEra, nat) + &self.display(LongYear, nat),
            _ => {}
        }
        let name = |list: &[localedata::Name], i: i16, long: bool| {
            list.get(i as usize)
                .map(|n| if long { n.full } else { n.abbrev })
                .unwrap_or("")
                .to_string()
        };
        let (value, text) = match code {
            ShortQuarter | LongQuarter => {
                let q = (f.month / 3).min(3);
                let t = if code == ShortQuarter {
                    self.loc.quarter_abbrevs[q as usize]
                } else {
                    self.loc.quarters[q as usize]
                };
                (f.month, t.to_string())
            }
            ShortMonth => (f.month, (f.month + 1).to_string()),
            LongMonth => (f.month, format!("{:02}", f.month + 1)),
            ShortDay => (f.day, f.day.to_string()),
            LongDay => (f.day, format!("{:02}", f.day)),
            LongYear => {
                let t = if cal.id == "gengou" {
                    format!("{:02}", f.year)
                } else {
                    f.year.to_string()
                };
                (f.year, t)
            }
            ShortYear => {
                let t = if f.year < 100 || era_table {
                    f.year.to_string()
                } else {
                    format!("{:02}", f.year % 100)
                };
                (f.year, t)
            }
            ShortDayName => return name(cal.days, f.weekday, false),
            LongDayName => return name(cal.days, f.weekday, true),
            ShortMonthName => return name(cal.months, f.month, false),
            LongMonthName => return name(cal.months, f.month, true),
            ShortEra => return name(cal.eras, f.era, false),
            LongEra => return name(cal.eras, f.era, true),
            LongYearAndEra => unreachable!(),
        };
        if nat > 0 {
            // The first year of a Japanese era is called gan.
            if cal.id == "gengou"
                && value == 1
                && matches!(code, ShortYear | LongYear)
                && matches!(nat, 1 | 2)
            {
                return "\u{5143}".to_string();
            }
            let mode = self.natnum_for_calendar(code, nat, value);
            if mode > 0 {
                return self.native(&text, mode);
            }
        }
        text
    }

    fn native(&self, s: &str, mode: u16) -> String {
        natnum::native_number_string(
            s,
            self.loc.lang,
            self.loc.country,
            mode,
            self.loc.decimal_sep.chars().next().unwrap_or('.'),
            self.loc.thousand_sep.chars().next().unwrap_or(','),
        )
    }

    /// `NatNumForCalendar`.
    fn natnum_for_calendar(&self, code: DisplayCode, nat: u16, value: i16) -> u16 {
        use DisplayCode::*;
        let lang = self.loc.lang;
        let is_short = ((code == ShortYear || code == LongYear) && value >= 100)
            || code == ShortQuarter
            || code == LongQuarter;
        if !matches!(lang, "zh" | "ja" | "ko") {
            return nat;
        }
        match nat {
            1 if !is_short => {
                if lang == "ja" {
                    4
                } else {
                    7
                }
            }
            2 if !is_short => {
                if lang == "ja" {
                    5
                } else {
                    8
                }
            }
            1..=3 => nat,
            4 if lang == "ko" => {
                if is_short {
                    9
                } else {
                    11
                }
            }
            _ => 0,
        }
    }
}

fn limit_op(t: i16) -> LimitOp {
    match t {
        1 => LimitOp::Eq,
        2 => LimitOp::Ne,
        3 => LimitOp::Lt,
        4 => LimitOp::Le,
        5 => LimitOp::Gt,
        6 => LimitOp::Ge,
        _ => LimitOp::No,
    }
}

/// `ImpCheckCondition`: -1 without a condition, else 1 or 0.
fn check_condition(v: f64, limit: f64, op: LimitOp) -> i16 {
    let r = match op {
        LimitOp::No => return -1,
        LimitOp::Eq => v == limit,
        LimitOp::Ne => v != limit,
        LimitOp::Lt => v < limit,
        LimitOp::Le => v <= limit,
        LimitOp::Gt => v > limit,
        LimitOp::Ge => v >= limit,
    };
    i16::from(r)
}

/// `ImpGetNumber`: the text up to `]`, with spaces removed from the code.
fn get_number(s: &mut Vec<char>, pos: &mut usize) -> (usize, String) {
    let start = *pos;
    let mut sym = String::new();
    while *pos < s.len() && s[*pos] != ']' {
        if s[*pos] == ' ' {
            s.remove(*pos);
        } else {
            sym.push(s[*pos]);
            *pos += 1;
        }
    }
    (*pos - start, sym)
}

/// The limit of a condition: a plain or scientific number in the locale's notation, as
/// `ImpSvNumberInputScan::IsNumberFormat` accepts it for a `NUMBER` or `SCIENTIFIC` type.
fn parse_limit(s: &str, loc: &LocaleData) -> Option<f64> {
    let t = s.replace(loc.decimal_sep, ".");
    let t = t.strip_prefix('+').unwrap_or(&t);
    let ok = !t.is_empty()
        && t.chars()
            .next()
            .is_some_and(|c| c.is_ascii_digit() || c == '-' || c == '.')
        && t.chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E'));
    if !ok {
        return None;
    }
    t.parse::<f64>().ok()
}

/// `ImpGetLanguageType`: the hexadecimal language of a `$-xxx` prefix.
fn get_language_type(s: &[char], mut pos: usize) -> u16 {
    let mut num: i64 = 0;
    let mut c = '\0';
    while pos < s.len() {
        c = s[pos];
        if c == ']' {
            break;
        }
        match c.to_digit(16) {
            Some(d) => num = num * 16 + i64::from(d),
            None => return LANGUAGE_DONTKNOW,
        }
        pos += 1;
    }
    if num != 0 && (c == ']' || pos == s.len()) && num <= i64::from(u16::MAX) {
        num as u16
    } else {
        LANGUAGE_DONTKNOW
    }
}

/// `IsSingleSymbol`: whether the `;` after `pos` is escaped by an odd run of `*`, `\` or `_`.
fn is_single_symbol(s: &[char], mut pos: usize) -> bool {
    let mut ret = false;
    while pos > 0 {
        if matches!(s[pos], '*' | '\\' | '_') {
            ret = !ret;
            pos -= 1;
        } else {
            return ret;
        }
    }
    ret
}

/// `String::ToInt32`: leading digits with an optional sign, 0 when there are none.
fn to_i32(s: &[char]) -> i32 {
    let mut it = s.iter().peekable();
    let mut neg = false;
    if let Some(&&c) = it.peek()
        && (c == '-' || c == '+')
    {
        neg = c == '-';
        it.next();
    }
    let mut n: i64 = 0;
    for &c in it {
        match c.to_digit(10) {
            Some(d) => n = (n * 10 + i64::from(d)).min(i64::from(i32::MAX)),
            None => break,
        }
    }
    (if neg { -n } else { n }) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn show(code: &str, lang: u16, v: f64) -> String {
        NumberFormat::new(code, lang)
            .unwrap_or_else(|e| panic!("{code}: error at {e}"))
            .output(v)
            .text
    }

    fn en(code: &str, v: f64) -> String {
        show(code, 0x0409, v)
    }

    #[test]
    fn numbers() {
        assert_eq!(en("0", 12.5), "13");
        assert_eq!(en("0", 12.4), "12");
        assert_eq!(en("0.00", 12.456), "12.46");
        assert_eq!(en("0%", 0.125), "13%");
        assert_eq!(en("0.00E+00", 12345.0), "1.23E+04");
        assert_eq!(en("0.0,", 123456.0), "123.5");
        assert_eq!(en("#,##0.00_);(#,##0.00)", -5.0), "(5.00)");
        assert_eq!(en("0.00_);[RED](0.00)", 440.0), "440.00 ");
        assert_eq!(en("#,##0.00;[RED]-#,##0.00", -3.0), "-3.00");
        assert_eq!(en("[<0]\"neg\";[>10]\"big\";0", 5.0), "5");
        assert_eq!(en("# ?/?", 1.25), "1 1/4");
        assert_eq!(show("#,##0", 0x0804, 1234.5), "1,235");
        assert_eq!(show("#,##0.00 [$€-407]", 0x0407, -1234.5), "-1.234,50000 €");
        assert_eq!(
            show("[NatNum1][$-804]#,##0.00", 0x0804, 12345.48),
            "一二、三四五．四八"
        );
    }

    #[test]
    fn dates_and_times() {
        assert_eq!(en("MM/DD/YY", 37623.75), "01/02/03");
        assert_eq!(en("HH:MM:SS AM/PM", 0.75), "06:00:00 PM");
        assert_eq!(en("[HH]:MM", 1.5), "36:00");
        assert_eq!(en("NNNN MMMM DD, YYYY", 37623.0), "Thursday,  January 02, 2003");
        assert_eq!(en("MMM D, YY", 37623.0), "Jan 2, 03");
        assert_eq!(en("WW QQ", 37623.0), "1 1st quarter");
        assert_eq!(
            en("YYYY-MM-DD HH:MM:SS.00", 37623.123456789),
            "2003-01-02 02:57:46.67"
        );
        assert_eq!(
            en("MM/DD/YYYY HH:MM:SS", -328849.9992824074),
            "08/15/999 00:01:02"
        );
    }

    #[test]
    fn text() {
        let t = |code: &str, s: &str| {
            NumberFormat::new(code, 0x0409)
                .unwrap()
                .output_text(s)
                .map(|o| o.text)
        };
        assert_eq!(t("@", "hi").as_deref(), Some("hi"));
        assert_eq!(t("\"x\"@\" y\"", "hi").as_deref(), Some("xhi y"));
    }

    #[test]
    fn errors() {
        assert!(NumberFormat::new("#,##0.00 ?/?", 0x0409).is_err());
    }
}
