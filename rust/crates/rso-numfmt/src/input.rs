//! Input recognition (`ImpSvNumberInputScan`, svl `zforfind.cxx`): what typed text means as a
//! number, a percentage, a currency amount, a fraction, a date, a time or a truth value, in a
//! locale and, optionally, matched against the cell's format.
//!
//! The date order is always the locale's (`NF_EVALDATEFORMAT_INTL`, the formatter's default),
//! dates are in the Gregorian calendar, and ISO 8601 time zones aren't read, as in AOO's build
//! (`NF_RECOGNIZE_ISO8601_TIMEZONES` is 0).

use rso_base::math::{self, ConversionStatus};
use rso_i18n::calendar;
use rso_i18n::localedata::LocaleData;

use crate::format::{DateOrder, NumberFormat, has_string_negative_sign};
use crate::scan::DigitGroupingIterator;
use crate::types::*;

/// `SV_MAX_ANZ_INPUT_STRINGS`: the most parts input can have.
const MAX_STRINGS: usize = 20;

const MATCHED_END: u8 = 0x01;
const MATCHED_MID: u8 = 0x02;
const MATCHED_START: u8 = 0x04;
const MATCHED_VIRGIN: u8 = 0x08;
const MATCHED_USED_AS_RETURN: u8 = 0x10;

/// The first year two-digit years count from (`utl::MiscCfg::GetYear2000`).
pub const DEFAULT_YEAR_2000: u16 = 1930;

/// `SvNumberFormatter::ExpandTwoDigitYear`.
pub fn expand_two_digit_year(year: u16, start: u16) -> u16 {
    if year < 100 {
        if year < start % 100 {
            year + (start / 100 + 1) * 100
        } else {
            year + (start / 100) * 100
        }
    } else {
        year
    }
}

/// A calendar date, as `Date` in tools.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ymd {
    pub year: i64,
    pub month: u32,
    pub day: u32,
}

/// What recognized input is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Recognized {
    /// The number: days since the null date for dates and times.
    pub value: f64,
    /// `NUMBERFORMAT_*`: the type the scan found, `NUMBERFORMAT_TEXT` for a number too large
    /// to keep.
    pub typ: i16,
    /// `GetDecPos`: where the decimal separator was, 0 for none.
    pub dec_pos: i16,
    /// `GetAnzNums`: how many numbers the input had.
    pub nums: u16,
}

/// The locale settings the scan reads, fixed for one call.
pub(crate) struct Intl<'a> {
    pub loc: &'a LocaleData,
    /// `GetTrueString` and `GetFalseString`: the locale's words for TRUE and FALSE, in upper
    /// case.
    pub true_str: &'a str,
    pub false_str: &'a str,
    /// The default currency symbol of the language (`GetCurrencyEntry(eLang).GetSymbol()`).
    pub currency: &'a str,
    pub null_date: Ymd,
    pub today: Ymd,
    pub year_2000: u16,
}

fn chars(s: &str) -> Vec<char> {
    s.chars().collect()
}

fn upper(s: &str) -> Vec<char> {
    s.to_uppercase().chars().collect()
}

/// `MyIsdigit`: ASCII digits only; native digits were turned into ASCII first.
fn is_digit(c: char) -> bool {
    c.is_ascii_digit()
}

/// The zero of each run of ten Unicode decimal digits beyond ASCII that locale data uses.
const DIGIT_ZEROS: &[u32] = &[
    0x0660, 0x06F0, 0x07C0, 0x0966, 0x09E6, 0x0A66, 0x0AE6, 0x0B66, 0x0BE6, 0x0C66, 0x0CE6, 0x0D66, 0x0E50,
    0x0ED0, 0x0F20, 0x1040, 0x17E0, 0x1810, 0x1946, 0xFF10,
];

fn native_digit(c: char) -> Option<char> {
    let u = c as u32;
    DIGIT_ZEROS
        .iter()
        .find(|&&z| (z..z + 10).contains(&u))
        .map(|&z| char::from(b'0' + (u - z) as u8))
}

/// `TransformInput`: native digits to ASCII, when the input has any.
fn transform_input(s: &mut [char]) {
    if s.iter().any(|&c| c as u32 >= 256 && native_digit(c).is_some()) {
        for c in s.iter_mut() {
            if let Some(d) = native_digit(*c) {
                *c = d;
            }
        }
    }
}

/// `StringToDouble`: an unsigned number with `.` as the decimal separator; with `fraction`,
/// all digits are decimals.
fn string_to_double(s: &[char], fraction: bool) -> f64 {
    let mut num = 0.0f64;
    let mut frac = 0.0f64;
    let mut exp = 0i32;
    let mut pre = !fraction;
    for &c in s {
        if c == '.' {
            pre = false;
        } else if pre {
            num = num * 10.0 + f64::from(c as u32 - '0' as u32);
        } else {
            frac = frac * 10.0 + f64::from(c as u32 - '0' as u32);
            exp -= 1;
        }
    }
    if frac != 0.0 {
        num + math::pow10_exp(frac, exp)
    } else {
        num
    }
}

/// `String::ToInt32` on a run of digits, saturating.
fn to_int(s: &[char]) -> i64 {
    let mut n: i64 = 0;
    for &c in s {
        if !c.is_ascii_digit() {
            break;
        }
        n = n
            .saturating_mul(10)
            .saturating_add(i64::from(c as u32 - '0' as u32));
    }
    n.min(i64::from(i32::MAX))
}

/// `StringContains`: whether `what` is at `pos` in `s`.
fn contains(what: &[char], s: &[char], pos: usize) -> bool {
    !what.is_empty() && pos + what.len() <= s.len() && &s[pos..pos + what.len()] == what
}

fn skip_char(c: char, s: &[char], pos: &mut usize) -> bool {
    if *pos < s.len() && s[*pos] == c {
        *pos += 1;
        true
    } else {
        false
    }
}

fn skip_blanks(s: &[char], pos: &mut usize) {
    while *pos < s.len() && s[*pos] == ' ' {
        *pos += 1;
    }
}

fn skip_string(what: &[char], s: &[char], pos: &mut usize) -> bool {
    if contains(what, s, *pos) {
        *pos += what.len();
        true
    } else {
        false
    }
}

/// `TransliterationWrapper::isEqual` with the formatter's IGNORE_CASE setting.
fn equal_ignore_case(a: &[char], b: &str) -> bool {
    let a: String = a.iter().collect();
    a.to_lowercase() == b.to_lowercase()
}

/// `ImpSvNumberInputScan`.
pub(crate) struct Scanner<'a> {
    intl: &'a Intl<'a>,
    dec_sep: Vec<char>,
    thousand_sep: Vec<char>,
    date_sep: Vec<char>,
    time_sep: Vec<char>,
    time100_sep: Vec<char>,
    dec_sep_in_date_seps: bool,
    month_text: Vec<Vec<char>>,
    abbrev_month_text: Vec<Vec<char>>,
    day_text: Vec<Vec<char>>,
    abbrev_day_text: Vec<Vec<char>>,
    upper_curr_symbol: Vec<char>,

    strs: Vec<Vec<char>>,
    is_num: Vec<bool>,
    nums: Vec<usize>,
    matched_all: u8,
    sign: i32,
    month: i32,
    month_pos: i32,
    time_pos: usize,
    dec_pos: i16,
    neg_check: i32,
    e_sign: i32,
    am_pm: i32,
    logical: i32,
    thousand: usize,
    pos_thousand_string: usize,
    scanned_type: i16,
    set_type: i16,
    string_scan_num_for: usize,
    string_scan_sign: i32,
    may_be_iso8601: u8,
}

impl<'a> Scanner<'a> {
    pub(crate) fn new(intl: &'a Intl<'a>) -> Self {
        let loc = intl.loc;
        let cal = loc.calendar();
        let dec_sep = chars(loc.decimal_sep);
        let date_sep = chars(loc.date_sep);
        let c = dec_sep.first().copied().unwrap_or('.');
        // ChangeIntl
        let dec_sep_in_date_seps = matches!(c, '-' | '/' | '.') || Some(&c) == date_sep.first();
        Scanner {
            intl,
            thousand_sep: chars(loc.thousand_sep),
            time_sep: chars(loc.time_sep),
            time100_sep: chars(loc.time100sec_sep),
            dec_sep,
            date_sep,
            dec_sep_in_date_seps,
            month_text: cal.months.iter().map(|m| upper(m.full)).collect(),
            abbrev_month_text: cal.months.iter().map(|m| upper(m.abbrev)).collect(),
            day_text: cal.days.iter().map(|d| upper(d.full)).collect(),
            abbrev_day_text: cal.days.iter().map(|d| upper(d.abbrev)).collect(),
            upper_curr_symbol: Vec::new(),
            strs: Vec::new(),
            is_num: Vec::new(),
            nums: Vec::new(),
            matched_all: MATCHED_VIRGIN,
            sign: 0,
            month: 0,
            month_pos: 0,
            time_pos: 0,
            dec_pos: 0,
            neg_check: 0,
            e_sign: 0,
            am_pm: 0,
            logical: 0,
            thousand: 0,
            pos_thousand_string: 0,
            scanned_type: NUMBERFORMAT_UNDEFINED,
            set_type: 0,
            string_scan_num_for: 0,
            string_scan_sign: 0,
            may_be_iso8601: 0,
        }
    }

    fn reset(&mut self) {
        self.strs.clear();
        self.is_num.clear();
        self.nums.clear();
        self.month = 0;
        self.month_pos = 0;
        self.time_pos = 0;
        self.sign = 0;
        self.e_sign = 0;
        self.dec_pos = 0;
        self.neg_check = 0;
        self.thousand = 0;
        self.scanned_type = NUMBERFORMAT_UNDEFINED;
        self.am_pm = 0;
        self.pos_thousand_string = 0;
        self.logical = 0;
        self.string_scan_num_for = 0;
        self.string_scan_sign = 0;
        self.matched_all = MATCHED_VIRGIN;
        self.may_be_iso8601 = 0;
    }

    fn n_strings(&self) -> usize {
        self.strs.len()
    }

    fn n_nums(&self) -> usize {
        self.nums.len()
    }

    /// `NextNumberStringSymbol`: the next run of digits or of other characters.
    fn next_symbol(s: &[char], pos: &mut usize) -> (Vec<char>, bool) {
        let start = *pos;
        if start >= s.len() {
            return (Vec::new(), false);
        }
        let number = is_digit(s[start]);
        let mut p = start + 1;
        while p < s.len() && is_digit(s[p]) == number {
            p += 1;
        }
        *pos = p;
        (s[start..p].to_vec(), number)
    }

    /// `SkipThousands`: joins `,000` blocks after a number into it. Like AOO, a block of fewer
    /// than three digits before other text stays read.
    fn skip_thousands(&self, s: &[char], pos: &mut usize, sym: &mut Vec<char>) -> bool {
        let sep = &self.thousand_sep;
        let mut p = *pos;
        let mut res = false;
        while contains(sep, s, p) {
            p += sep.len();
            let mut count = 0;
            while count < 3 && p < s.len() && is_digit(s[p]) {
                sym.push(s[p]);
                p += 1;
                count += 1;
            }
            if count == 3 {
                res = true;
                continue;
            }
            if p >= s.len() {
                // Ended inside a block: put the digits and the separator back.
                sym.truncate(sym.len() - count);
                p -= count + sep.len();
            }
            break;
        }
        *pos = p;
        res
    }

    /// `NumberStringDivision`.
    fn division(&mut self, s: &[char]) {
        let mut pos = 0;
        while pos < s.len() && self.strs.len() < MAX_STRINGS {
            let (mut sym, number) = Self::next_symbol(s, &mut pos);
            let i = self.strs.len();
            if number {
                self.nums.push(i);
                if i >= MAX_STRINGS - 7
                    && self.pos_thousand_string == 0
                    && self.skip_thousands(s, &mut pos, &mut sym)
                {
                    self.pos_thousand_string = i;
                }
            }
            self.strs.push(sym);
            self.is_num.push(number);
        }
    }

    /// `GetThousandSep`: exactly `,111` in {3} grouping, or `,11` in {3,2}.
    fn get_thousand_sep(&self, s: &[char], pos: &mut usize, string_pos: usize) -> bool {
        let sep = &self.thousand_sep;
        let space_break = sep.len() == 1 && sep[0] == '\u{a0}' && s.len() == 1 && s[0] == ' ';
        if !((s == sep.as_slice() || space_break)
            && string_pos + 1 < self.n_strings()
            && self.is_num[string_pos + 1])
        {
            return false;
        }
        let mut grouping = DigitGroupingIterator::new(self.intl.loc.digit_grouping());
        let len = self.strs[string_pos + 1].len() as i32;
        let first = grouping.get();
        grouping.advance();
        if len == first || len == grouping.get() || self.pos_thousand_string == string_pos + 1 {
            *pos += sep.len();
            return true;
        }
        false
    }

    /// `GetLogical`.
    fn get_logical(&self, s: &[char]) -> i32 {
        if s == chars(self.intl.true_str).as_slice() {
            1
        } else if s == chars(self.intl.false_str).as_slice() {
            -1
        } else {
            0
        }
    }

    /// `GetMonth`: a month name at `pos`, its number from 1, negative when abbreviated.
    fn get_month(&self, s: &[char], pos: &mut usize) -> i32 {
        if s.len() > *pos {
            for i in 0..self.month_text.len() {
                if contains(&self.month_text[i], s, *pos) {
                    *pos += self.month_text[i].len();
                    return i as i32 + 1;
                } else if contains(&self.abbrev_month_text[i], s, *pos) {
                    *pos += self.abbrev_month_text[i].len();
                    return -(i as i32 + 1);
                } else if i == 8
                    && self.abbrev_month_text[i] == chars("SEPT")
                    && contains(&chars("SEP"), s, *pos)
                {
                    // #102136#: SEP for SEPT.
                    *pos += 3;
                    return -(i as i32 + 1);
                }
            }
        }
        0
    }

    /// `GetDayOfWeek`: a weekday name at `pos`, its number from 1, negative when abbreviated.
    fn get_day_of_week(&self, s: &[char], pos: &mut usize) -> i32 {
        if s.len() > *pos {
            for i in 0..self.day_text.len() {
                if contains(&self.day_text[i], s, *pos) {
                    *pos += self.day_text[i].len();
                    return i as i32 + 1;
                }
                if contains(&self.abbrev_day_text[i], s, *pos) {
                    *pos += self.abbrev_day_text[i].len();
                    return -(i as i32 + 1);
                }
            }
        }
        0
    }

    /// `GetCurrency`: the language's currency symbol, or the format's own.
    fn get_currency(&mut self, s: &[char], pos: &mut usize, format: Option<&NumberFormat>) -> bool {
        if s.len() > *pos {
            if self.upper_curr_symbol.is_empty() {
                self.upper_curr_symbol = upper(self.intl.currency);
            }
            if contains(&self.upper_curr_symbol, s, *pos) {
                *pos += self.upper_curr_symbol.len();
                return true;
            }
            if let Some(sym) = format.and_then(|f| f.new_currency_symbol()) {
                let sym = upper(sym);
                if sym.len() <= s.len() - *pos && contains(&sym, s, *pos) {
                    *pos += sym.len();
                    return true;
                }
            }
        }
        false
    }

    /// `GetTimeAmPm`.
    fn get_time_am_pm(&mut self, s: &[char], pos: &mut usize) -> bool {
        if s.len() > *pos {
            let loc = self.intl.loc;
            if contains(&upper(loc.am), s, *pos) {
                self.am_pm = 1;
                *pos += loc.am.chars().count();
                return true;
            } else if contains(&upper(loc.pm), s, *pos) {
                self.am_pm = -1;
                *pos += loc.pm.chars().count();
                return true;
            }
        }
        false
    }

    fn get_dec_sep(&self, s: &[char], pos: &mut usize) -> bool {
        s.len() > *pos && skip_string(&self.dec_sep, s, pos)
    }

    fn get_time100_sec_sep(&self, s: &[char], pos: &mut usize) -> bool {
        s.len() > *pos && skip_string(&self.time100_sep, s, pos)
    }

    /// `GetSign`: `+`, `-` or an opening parenthesis.
    fn get_sign(&mut self, s: &[char], pos: &mut usize) -> i32 {
        if s.len() > *pos {
            match s[*pos] {
                '+' => {
                    *pos += 1;
                    return 1;
                }
                '(' => {
                    self.neg_check = 1;
                    *pos += 1;
                    return -1;
                }
                '-' => {
                    *pos += 1;
                    return -1;
                }
                _ => {}
            }
        }
        0
    }

    fn get_e_sign(s: &[char], pos: &mut usize) -> i32 {
        if s.len() > *pos {
            match s[*pos] {
                '+' => {
                    *pos += 1;
                    return 1;
                }
                '-' => {
                    *pos += 1;
                    return -1;
                }
                _ => {}
            }
        }
        0
    }

    /// `GetNextNumber`: steps over a number.
    fn get_next_number(&self, i: &mut usize, j: &mut usize) -> bool {
        if *i < self.n_strings() && self.is_num[*i] {
            *j += 1;
            *i += 1;
            true
        } else {
            false
        }
    }

    fn num(&self, j: usize) -> &[char] {
        &self.strs[self.nums[j]]
    }

    /// `GetTimeRef`: the time from the numbers from `index` on, as a fraction of a day.
    fn time_ref(&self, mut index: usize, count: usize) -> f64 {
        let start = index;
        let mut hour: u32;
        let mut minute = 0u32;
        let mut second = 0u32;
        let mut second100 = 0.0;
        if self.dec_pos == 2 && (count == 3 || count == 2) {
            hour = 0;
        } else if index - start < count {
            hour = to_int(self.num(index)) as u32 & 0xFFFF;
            index += 1;
        } else {
            hour = 0;
        }
        if self.dec_pos == 2 && count == 2 {
            minute = 0;
        } else if index - start < count {
            minute = to_int(self.num(index)) as u32 & 0xFFFF;
            index += 1;
        }
        if index - start < count {
            second = to_int(self.num(index)) as u32 & 0xFFFF;
            index += 1;
        }
        if index - start < count {
            second100 = string_to_double(self.num(index), true);
        }
        if self.am_pm == -1 && hour != 12 {
            hour += 12;
        } else if self.am_pm == 1 && hour == 12 {
            hour = 0;
        }
        (f64::from(hour) * 3600.0 + f64::from(minute) * 60.0 + f64::from(second) + second100) / 86400.0
    }

    /// `ImplGetDay`: 0 when not a day.
    fn get_day(&self, j: usize) -> i64 {
        let s = self.num(j);
        if s.len() <= 2 {
            let n = to_int(s);
            if n <= 31 {
                return n;
            }
        }
        0
    }

    /// `ImplGetMonth`: from 0, 12 when not a month.
    fn get_month_num(&self, j: usize) -> i64 {
        let months = self.month_text.len() as i64;
        let s = self.num(j);
        if s.len() <= 2 {
            let n = to_int(s);
            if 0 < n && n <= months {
                return n - 1;
            }
        }
        months
    }

    /// `ImplGetYear`: two-digit years expanded, 0 when not a year.
    fn get_year(&self, j: usize) -> i64 {
        let s = self.num(j);
        if s.len() <= 4 {
            let y = (to_int(s) & 0xFFFF) as u16;
            return i64::from(expand_two_digit_year(y, self.intl.year_2000));
        }
        0
    }

    fn may_be_iso8601(&mut self) -> bool {
        if self.may_be_iso8601 == 0 {
            self.may_be_iso8601 =
                if self.n_nums() >= 3 && self.nums[0] < self.n_strings() && to_int(self.num(0)) > 31 {
                    1
                } else {
                    2
                };
        }
        self.may_be_iso8601 == 1
    }

    /// `GetDateRef`: the date as days since the null date; `counter` gets how many numbers
    /// it used.
    ///
    /// Calc reads dates with `NF_EVALDATEFORMAT_INTL_FORMAT`: into a date format, the
    /// locale's order first and the format's next, or the format's first when the input
    /// matched the format's strings.
    fn date_ref(&mut self, counter: &mut usize, format: Option<&NumberFormat>) -> Option<f64> {
        let locale = DateOrder::of_locale(self.intl.loc);
        let tries: Vec<(DateOrder, u32)> = match format {
            Some(f) if f.format_type() & NUMBERFORMAT_DATE == NUMBERFORMAT_DATE => {
                let own = (f.date_order(), f.exact_date_order());
                if self.matched_all != 0 {
                    vec![own, (locale, 0)]
                } else {
                    vec![(locale, 0), own]
                }
            }
            _ => vec![(locale, 0)],
        };
        tries
            .into_iter()
            .find_map(|(order, exact)| self.date_ref_in(counter, order, exact))
    }

    /// One try of `GetDateRef` with a date order, and the format's exact order when it is
    /// the format's turn.
    fn date_ref_in(&mut self, counter: &mut usize, date_fmt: DateOrder, exact: u32) -> Option<f64> {
        let t = self.intl.today;
        let mut cal = Cal {
            year: t.year,
            month: t.month as i64 - 1,
            day: 1,
        };
        *counter = 0;
        let mut res = true;
        let month = i64::from(self.month.abs()) - 1;
        match self.n_nums() {
            0 => {
                if self.month_pos != 0 {
                    cal.month = month;
                } else {
                    res = false;
                }
            }
            1 => {
                *counter = 1;
                match self.month_pos {
                    0 => cal.day = self.get_day(0),
                    1 => {
                        cal.month = month;
                        match date_fmt {
                            DateOrder::Mdy | DateOrder::Ymd => cal.day = self.get_day(0),
                            DateOrder::Dmy => cal.year = self.get_year(0),
                        }
                    }
                    3 => {
                        cal.month = month;
                        match date_fmt {
                            DateOrder::Dmy => cal.day = self.get_day(0),
                            DateOrder::Ymd => cal.year = self.get_year(0),
                            DateOrder::Mdy => res = false,
                        }
                    }
                    _ => res = false,
                }
            }
            2 => {
                *counter = 2;
                let mut had_exact = false;
                if self.month_pos == 0 && 0xff < exact && exact <= 0xffff {
                    // Formatted as a date with exactly two parts.
                    had_exact = true;
                    for (part, j) in [((exact >> 8) & 0xff, 0), (exact & 0xff, 1)] {
                        match part as u8 {
                            b'Y' => cal.year = self.get_year(j),
                            b'M' => cal.month = self.get_month_num(j),
                            b'D' => cal.day = self.get_day(j),
                            _ => had_exact = false,
                        }
                    }
                }
                let exact_done = had_exact && cal.valid();
                if self.month_pos == 0 && !had_exact && exact != 0 {
                    cal = Cal {
                        year: t.year,
                        month: t.month as i64 - 1,
                        day: t.day as i64,
                    };
                }
                if !exact_done {
                    match self.month_pos {
                        0 => match date_fmt {
                            DateOrder::Mdy => {
                                cal.day = self.get_day(1);
                                cal.month = self.get_month_num(0);
                                if !cal.valid() {
                                    cal.day = 1;
                                    cal.month = self.get_month_num(0);
                                    cal.year = self.get_year(1);
                                }
                            }
                            DateOrder::Dmy => {
                                cal.day = self.get_day(0);
                                cal.month = self.get_month_num(1);
                                if !cal.valid() {
                                    cal.day = 1;
                                    cal.month = self.get_month_num(0);
                                    cal.year = self.get_year(1);
                                }
                            }
                            DateOrder::Ymd => {
                                cal.day = self.get_day(1);
                                cal.month = self.get_month_num(0);
                                if !cal.valid() {
                                    cal.day = 1;
                                    cal.month = self.get_month_num(1);
                                    cal.year = self.get_year(0);
                                }
                            }
                        },
                        1 => {
                            // Valid as MDY in almost any order; no (M)YD unless a format says so.
                            cal.month = month;
                            if (exact >> 8) & 0xff == u32::from(b'Y') && exact & 0xff == u32::from(b'D') {
                                cal.day = self.get_day(1);
                                cal.year = self.get_year(0);
                            } else {
                                cal.day = self.get_day(0);
                                cal.year = self.get_year(1);
                            }
                        }
                        2 => {
                            cal.month = month;
                            match date_fmt {
                                DateOrder::Mdy | DateOrder::Dmy => {
                                    cal.day = self.get_day(0);
                                    cal.year = self.get_year(1);
                                }
                                DateOrder::Ymd => {
                                    cal.day = self.get_day(1);
                                    cal.year = self.get_year(0);
                                }
                            }
                        }
                        _ => res = false,
                    }
                }
            }
            _ => match self.month_pos {
                0 => {
                    *counter = 3;
                    if self.time_pos > 1
                        && let Some(j) = self.nums.iter().position(|&n| n == self.time_pos - 2)
                    {
                        *counter = j;
                    }
                    let df = if self.may_be_iso8601() {
                        DateOrder::Ymd
                    } else {
                        date_fmt
                    };
                    match df {
                        DateOrder::Mdy => {
                            cal.day = self.get_day(1);
                            cal.month = self.get_month_num(0);
                            if *counter > 2 {
                                cal.year = self.get_year(2);
                            }
                        }
                        DateOrder::Dmy => {
                            cal.day = self.get_day(0);
                            cal.month = self.get_month_num(1);
                            if *counter > 2 {
                                cal.year = self.get_year(2);
                            }
                        }
                        DateOrder::Ymd => {
                            if *counter > 2 {
                                cal.day = self.get_day(2);
                            }
                            cal.month = self.get_month_num(1);
                            cal.year = self.get_year(0);
                        }
                    }
                }
                1 => {
                    *counter = 2;
                    match date_fmt {
                        DateOrder::Mdy => {
                            cal.day = self.get_day(0);
                            cal.month = month;
                            cal.year = self.get_year(1);
                        }
                        _ => res = false,
                    }
                }
                2 => {
                    *counter = 2;
                    cal.month = month;
                    match date_fmt {
                        DateOrder::Dmy => {
                            cal.day = self.get_day(0);
                            cal.year = self.get_year(1);
                        }
                        DateOrder::Ymd => {
                            cal.day = self.get_day(1);
                            cal.year = self.get_year(0);
                        }
                        DateOrder::Mdy => res = false,
                    }
                }
                _ => {
                    *counter = 2;
                    res = false;
                }
            },
        }
        if res && cal.valid() {
            let n = self.intl.null_date;
            let j = calendar::jdn(cal.year, cal.month as u32 + 1, cal.day as u32);
            Some((j - calendar::jdn(n.year, n.month, n.day)) as f64)
        } else {
            None
        }
    }

    /// `MatchedReturn`: a failed step still succeeds when the format matched so far.
    fn matched_return(&mut self) -> bool {
        if self.matched_all & !MATCHED_VIRGIN != 0 {
            self.matched_all |= MATCHED_USED_AS_RETURN;
            return true;
        }
        false
    }

    /// `ScanStringNumFor`: whether the input string at symbol `n_string` of the format (the
    /// last for `u16::MAX`) matches the format's string there.
    fn scan_string_num_for(
        &mut self,
        s: &[char],
        pos: usize,
        format: Option<&NumberFormat>,
        n_string: u16,
        dont_detect_negation: bool,
    ) -> bool {
        let Some(format) = format else { return false };
        let mut string: Vec<char> = s.to_vec();
        let mut found = false;
        let mut first = true;
        let mut sub;
        loop {
            sub = self.string_scan_num_for;
            loop {
                match format.num_for_string(sub, n_string, true) {
                    Some(p) if equal_ignore_case(&string, p) => {
                        found = true;
                        break;
                    }
                    _ if sub < 2 => sub += 1,
                    _ => break,
                }
            }
            if !found && first && pos > 0 {
                first = false;
                string.drain(..pos.min(string.len()));
                continue;
            }
            break;
        }
        if !found {
            if !dont_detect_negation
                && n_string == 0
                && !first
                && self.sign < 0
                && format.negative_real_negative()
            {
                // Simply negated twice? --1
                string.retain(|&c| c != ' ');
                if string == ['-'] {
                    found = true;
                    self.string_scan_sign = -1;
                    sub = 0;
                }
            }
            if !found {
                return false;
            }
        } else if !dont_detect_negation && sub == 1 && format.negative_real_negative() {
            if self.string_scan_sign < 0 {
                if self.sign < 0 && self.string_scan_num_for != 1 {
                    self.string_scan_sign = 1; // triple negated --1 yyy
                }
            } else if self.string_scan_sign == 0 {
                if self.sign < 0 {
                    let text: String = string.iter().collect();
                    if (n_string == 0 && !first && has_string_negative_sign(&text))
                        || format.negative_without_sign()
                    {
                        self.string_scan_sign = -1;
                    }
                } else {
                    self.string_scan_sign = -1;
                }
            } else {
                self.string_scan_sign = -1;
            }
        }
        self.string_scan_num_for = sub;
        true
    }

    /// `ScanStartString`: the text before the first number.
    fn scan_start_string(&mut self, s: &[char], format: Option<&NumberFormat>) -> bool {
        let mut pos = 0;
        skip_blanks(s, &mut pos);
        self.sign = self.get_sign(s, &mut pos);
        if self.sign != 0 {
            skip_blanks(s, &mut pos);
        }
        // #102371# match against the format only if the start string isn't just a sign.
        if self.matched_all != 0 && !(self.sign != 0 && s.len() == 1) {
            if self.scan_string_num_for(s, pos, format, 0, true) {
                self.matched_all |= MATCHED_START;
            } else {
                self.matched_all = 0;
            }
        }
        if self.get_dec_sep(s, &mut pos) {
            self.dec_pos = 1;
            skip_blanks(s, &mut pos);
        } else if self.get_currency(s, &mut pos, format) {
            self.scanned_type = NUMBERFORMAT_CURRENCY;
            skip_blanks(s, &mut pos);
            if self.sign == 0 {
                self.sign = self.get_sign(s, &mut pos);
                if self.sign != 0 {
                    skip_blanks(s, &mut pos);
                }
            }
            if self.get_dec_sep(s, &mut pos) {
                self.dec_pos = 1;
                skip_blanks(s, &mut pos);
            }
        } else {
            self.month = self.get_month(s, &mut pos);
            if self.month != 0 {
                self.scanned_type = NUMBERFORMAT_DATE;
                self.month_pos = 1;
                if self.month < 0 {
                    skip_char('.', s, &mut pos);
                }
                skip_blanks(s, &mut pos);
            } else {
                let dow = self.get_day_of_week(s, &mut pos);
                if dow != 0 {
                    self.scanned_type = NUMBERFORMAT_DATE;
                    if pos < s.len() {
                        if dow < 0 {
                            if s[pos] == '.' {
                                pos += 1;
                            }
                        } else {
                            skip_blanks(s, &mut pos);
                            skip_string(&chars(self.intl.loc.long_date_day_of_week_sep), s, &mut pos);
                        }
                        skip_blanks(s, &mut pos);
                        self.month = self.get_month(s, &mut pos);
                        if self.month != 0 {
                            self.month_pos = 1;
                            if self.month < 0 {
                                skip_char('.', s, &mut pos);
                            }
                            skip_blanks(s, &mut pos);
                        }
                    }
                }
            }
        }
        if pos < s.len() && !self.scan_string_num_for(s, pos, format, 0, false) {
            return self.matched_return();
        }
        true
    }

    /// The date separator, or `.`, `/` or `-` where the time separator isn't that.
    fn skip_date_sep(&self, s: &[char], pos: &mut usize) -> bool {
        let c_time = self.time_sep.first().copied().unwrap_or('\0');
        skip_string(&self.date_sep, s, pos)
            || (c_time != '.' && skip_char('.', s, pos))
            || (c_time != '/' && skip_char('/', s, pos))
            || (c_time != '-' && skip_char('-', s, pos))
    }

    /// `ScanMidString`: the text between two numbers.
    fn scan_mid_string(&mut self, s: &[char], string_pos: usize, format: Option<&NumberFormat>) -> bool {
        let mut pos = 0;
        let old_type = self.scanned_type;
        if self.matched_all != 0 {
            if self.scan_string_num_for(s, 0, format, string_pos as u16, false) {
                self.matched_all |= MATCHED_MID;
            } else {
                self.matched_all = 0;
            }
        }
        skip_blanks(s, &mut pos);
        if self.get_dec_sep(s, &mut pos) {
            if self.dec_pos == 1 || self.dec_pos == 3 {
                return self.matched_return();
            } else if self.dec_pos == 2 {
                if self.dec_sep_in_date_seps {
                    if !matches!(
                        self.scanned_type,
                        NUMBERFORMAT_UNDEFINED | NUMBERFORMAT_DATE | NUMBERFORMAT_DATETIME
                    ) {
                        return self.matched_return();
                    }
                    if self.scanned_type == NUMBERFORMAT_UNDEFINED {
                        self.scanned_type = NUMBERFORMAT_DATE;
                    }
                    skip_blanks(s, &mut pos);
                } else {
                    return self.matched_return();
                }
            } else {
                self.dec_pos = 2;
                skip_blanks(s, &mut pos);
            }
        } else if self.scanned_type & NUMBERFORMAT_TIME == NUMBERFORMAT_TIME
            && self.get_time100_sec_sep(s, &mut pos)
        {
            if self.dec_pos != 0 {
                return self.matched_return();
            }
            self.dec_pos = 2;
            skip_blanks(s, &mut pos);
        }

        if skip_char('/', s, &mut pos) {
            if self.scanned_type != NUMBERFORMAT_UNDEFINED && self.scanned_type != NUMBERFORMAT_DATE {
                return self.matched_return();
            } else if self.scanned_type != NUMBERFORMAT_DATE
                && (self.set_type == NUMBERFORMAT_FRACTION || (self.n_nums() == 3 && string_pos > 2))
            {
                skip_blanks(s, &mut pos);
                self.scanned_type = NUMBERFORMAT_FRACTION;
            } else {
                pos -= 1;
            }
        }

        if self.get_thousand_sep(s, &mut pos, string_pos) {
            if self.scanned_type != NUMBERFORMAT_UNDEFINED && self.scanned_type != NUMBERFORMAT_CURRENCY {
                return self.matched_return();
            }
            self.thousand += 1;
        }

        skip_blanks(s, &mut pos);
        if self.skip_date_sep(s, &mut pos) {
            if self.scanned_type != NUMBERFORMAT_UNDEFINED && self.scanned_type != NUMBERFORMAT_DATE {
                return self.matched_return();
            }
            skip_blanks(s, &mut pos);
            self.scanned_type = NUMBERFORMAT_DATE;
            let tmp = self.get_month(s, &mut pos);
            if self.month != 0 && tmp != 0 {
                return self.matched_return();
            }
            if tmp != 0 {
                self.month = tmp;
                self.month_pos = 2;
                if !(self.month < 0 && skip_char('.', s, &mut pos)) && !skip_char('-', s, &mut pos) {
                    skip_string(&chars(self.intl.loc.long_date_month_sep), s, &mut pos);
                }
                skip_blanks(s, &mut pos);
            }
        }

        let temp_month = self.get_month(s, &mut pos);
        if temp_month != 0 {
            if self.month != 0 {
                return self.matched_return();
            }
            if self.scanned_type != NUMBERFORMAT_UNDEFINED && self.scanned_type != NUMBERFORMAT_DATE {
                return self.matched_return();
            }
            self.scanned_type = NUMBERFORMAT_DATE;
            self.month = temp_month;
            self.month_pos = 2;
            if self.month < 0 {
                skip_char('.', s, &mut pos);
            }
            skip_string(&chars(self.intl.loc.long_date_month_sep), s, &mut pos);
            skip_blanks(s, &mut pos);
        }

        if skip_char('E', s, &mut pos) || skip_char('e', s, &mut pos) {
            if self.scanned_type != NUMBERFORMAT_UNDEFINED {
                return self.matched_return();
            }
            skip_blanks(s, &mut pos);
            self.scanned_type = NUMBERFORMAT_SCIENTIFIC;
            if self.thousand + 2 == self.n_nums() && self.dec_pos == 2 {
                self.dec_pos = 3; // 1,100.E2
            }
            self.e_sign = Self::get_e_sign(s, &mut pos);
            skip_blanks(s, &mut pos);
        }

        let time_sep = self.time_sep.clone();
        if skip_string(&time_sep, s, &mut pos) {
            if self.dec_pos != 0 {
                if self.dec_sep_in_date_seps {
                    if self.scanned_type != NUMBERFORMAT_DATE && self.scanned_type != NUMBERFORMAT_DATETIME {
                        return self.matched_return();
                    }
                    if self.scanned_type == NUMBERFORMAT_DATE {
                        self.dec_pos = 0;
                    }
                } else {
                    return self.matched_return();
                }
            }
            if matches!(self.scanned_type, NUMBERFORMAT_DATE | NUMBERFORMAT_DATETIME) && self.n_nums() > 3 {
                skip_blanks(s, &mut pos);
                self.scanned_type = NUMBERFORMAT_DATETIME;
            } else if self.scanned_type != NUMBERFORMAT_UNDEFINED && self.scanned_type != NUMBERFORMAT_TIME {
                return self.matched_return();
            } else {
                skip_blanks(s, &mut pos);
                self.scanned_type = NUMBERFORMAT_TIME;
            }
            if self.time_pos == 0 {
                self.time_pos = string_pos + 1;
            }
        }

        if pos < s.len() && self.scanned_type == NUMBERFORMAT_DATE {
            if self.month_pos == 1 && DateOrder::of_locale_long(self.intl.loc) == DateOrder::Mdy {
                // #68232# ", " in "September 5, 1999"
                if skip_string(&chars(self.intl.loc.long_date_day_sep), s, &mut pos) {
                    skip_blanks(s, &mut pos);
                }
            } else if string_pos == 5 && pos == 0 && s == ['T'] && self.may_be_iso8601() {
                pos += 1; // yyyy-mm-ddThh:mm
            }
        }

        if pos < s.len() {
            if self.matched_all & !MATCHED_VIRGIN != 0 {
                self.scanned_type = old_type;
            } else {
                return false;
            }
        }
        true
    }

    /// `ScanEndString`: the text after the last number.
    fn scan_end_string(&mut self, s: &[char], format: Option<&NumberFormat>) -> bool {
        let mut pos = 0;
        if self.matched_all != 0 {
            if self.scan_string_num_for(s, 0, format, u16::MAX, false) {
                self.matched_all |= MATCHED_END;
            } else {
                self.matched_all = 0;
            }
        }
        skip_blanks(s, &mut pos);
        if self.get_dec_sep(s, &mut pos) {
            if self.dec_pos == 1 || self.dec_pos == 3 {
                return self.matched_return();
            } else if self.dec_pos == 2 {
                if self.dec_sep_in_date_seps {
                    if !matches!(
                        self.scanned_type,
                        NUMBERFORMAT_UNDEFINED | NUMBERFORMAT_DATE | NUMBERFORMAT_DATETIME
                    ) {
                        return self.matched_return();
                    }
                    if self.scanned_type == NUMBERFORMAT_UNDEFINED {
                        self.scanned_type = NUMBERFORMAT_DATE;
                    }
                    skip_blanks(s, &mut pos);
                } else {
                    return self.matched_return();
                }
            } else {
                self.dec_pos = 3;
                skip_blanks(s, &mut pos);
            }
        }

        if self.sign == 0 && self.scanned_type != NUMBERFORMAT_DATE {
            self.sign = self.get_sign(s, &mut pos);
            if self.neg_check != 0 {
                return self.matched_return();
            }
        }

        skip_blanks(s, &mut pos);
        if self.neg_check != 0 && skip_char(')', s, &mut pos) {
            self.neg_check = 0;
            skip_blanks(s, &mut pos);
        }

        if self.get_currency(s, &mut pos, format) {
            if self.scanned_type != NUMBERFORMAT_UNDEFINED {
                return self.matched_return();
            }
            skip_blanks(s, &mut pos);
            self.scanned_type = NUMBERFORMAT_CURRENCY;
            if self.sign == 0 {
                self.sign = self.get_sign(s, &mut pos);
                skip_blanks(s, &mut pos);
                if self.neg_check != 0 {
                    return self.matched_return();
                }
            }
            if self.neg_check != 0
                && self.scanned_type == NUMBERFORMAT_CURRENCY
                && skip_char(')', s, &mut pos)
            {
                self.neg_check = 0;
                skip_blanks(s, &mut pos);
            }
        }

        if skip_char('%', s, &mut pos) {
            if self.scanned_type != NUMBERFORMAT_UNDEFINED {
                return self.matched_return();
            }
            skip_blanks(s, &mut pos);
            self.scanned_type = NUMBERFORMAT_PERCENT;
        }

        let time_sep = self.time_sep.clone();
        if skip_string(&time_sep, s, &mut pos) {
            if self.dec_pos != 0 {
                return self.matched_return();
            }
            if self.scanned_type == NUMBERFORMAT_DATE && self.n_nums() > 2 {
                skip_blanks(s, &mut pos);
                self.scanned_type = NUMBERFORMAT_DATETIME;
            } else if self.scanned_type != NUMBERFORMAT_UNDEFINED && self.scanned_type != NUMBERFORMAT_TIME {
                return self.matched_return();
            } else {
                skip_blanks(s, &mut pos);
                self.scanned_type = NUMBERFORMAT_TIME;
            }
            if self.time_pos == 0 {
                self.time_pos = self.n_strings();
            }
        }

        if self.skip_date_sep(s, &mut pos) {
            if self.scanned_type != NUMBERFORMAT_UNDEFINED && self.scanned_type != NUMBERFORMAT_DATE {
                return self.matched_return();
            }
            skip_blanks(s, &mut pos);
            self.scanned_type = NUMBERFORMAT_DATE;
            let tmp = self.get_month(s, &mut pos);
            if self.month != 0 && tmp != 0 {
                return self.matched_return();
            }
            if tmp != 0 {
                self.month = tmp;
                self.month_pos = 3;
                if self.month < 0 {
                    skip_char('.', s, &mut pos);
                }
                skip_blanks(s, &mut pos);
            }
        }

        let temp_month = self.get_month(s, &mut pos);
        if temp_month != 0 {
            if self.month != 0 {
                return self.matched_return();
            }
            if self.scanned_type != NUMBERFORMAT_UNDEFINED && self.scanned_type != NUMBERFORMAT_DATE {
                return self.matched_return();
            }
            self.scanned_type = NUMBERFORMAT_DATE;
            self.month = temp_month;
            self.month_pos = 3;
            if self.month < 0 {
                skip_char('.', s, &mut pos);
            }
            skip_blanks(s, &mut pos);
        }

        let orig_pos = pos;
        if self.get_time_am_pm(s, &mut pos) {
            if !matches!(
                self.scanned_type,
                NUMBERFORMAT_UNDEFINED | NUMBERFORMAT_TIME | NUMBERFORMAT_DATETIME
            ) {
                return self.matched_return();
            }
            // 6.78am isn't 6 seconds and 78 hundredths in the morning unless scanned as time.
            if self.scanned_type != NUMBERFORMAT_TIME && self.dec_pos == 2 && self.n_nums() == 2 {
                pos = orig_pos;
            } else {
                skip_blanks(s, &mut pos);
                if self.scanned_type != NUMBERFORMAT_DATETIME {
                    self.scanned_type = NUMBERFORMAT_TIME;
                }
            }
        }

        if self.neg_check != 0 && skip_char(')', s, &mut pos) {
            if self.scanned_type == NUMBERFORMAT_CURRENCY {
                self.neg_check = 0;
                skip_blanks(s, &mut pos);
            } else {
                return self.matched_return();
            }
        }

        if pos < s.len() && matches!(self.scanned_type, NUMBERFORMAT_DATE | NUMBERFORMAT_DATETIME) {
            // A weekday is just read past.
            let old_pos = pos;
            let sep = chars(self.intl.loc.long_date_day_of_week_sep);
            if contains(&sep, s, pos) {
                pos += sep.len();
                skip_blanks(s, &mut pos);
            }
            let dow = self.get_day_of_week(s, &mut pos);
            if dow != 0 {
                if pos < s.len() {
                    if dow < 0 && s[pos] == '.' {
                        pos += 1;
                    }
                    skip_blanks(s, &mut pos);
                }
            } else {
                pos = old_pos;
            }
        }

        !(pos < s.len() && !self.scan_string_num_for(s, pos, format, u16::MAX, false))
    }

    /// `IsNumberFormatMain`: finds the type of the input, `false` for text.
    fn main(&mut self, s: &[char], format: Option<&NumberFormat>) -> bool {
        self.reset();
        self.division(s);
        if self.n_strings() >= MAX_STRINGS {
            return false;
        }
        if self.n_nums() == 0 {
            if self.n_strings() > 0 {
                let t: String = self.strs[0].iter().collect();
                let t: Vec<char> = t.trim_matches(' ').chars().collect();
                self.logical = self.get_logical(&t);
                if self.logical != 0 {
                    self.scanned_type = NUMBERFORMAT_LOGICAL;
                    self.matched_all &= !MATCHED_VIRGIN;
                    return true;
                }
            }
            return false;
        }

        let mut i = 0;
        let mut j = 0;
        let is_dec = |sc: &Self, i: usize| i >= sc.n_strings() || sc.strs[i] == sc.dec_sep;
        match self.n_nums() {
            1 => {
                if self.get_next_number(&mut i, &mut j) {
                    if self.set_type == NUMBERFORMAT_FRACTION && is_dec(self, i) {
                        self.scanned_type = NUMBERFORMAT_FRACTION;
                        self.matched_all &= !MATCHED_VIRGIN;
                        return true;
                    }
                } else {
                    let st = self.strs[i].clone();
                    if !self.scan_start_string(&st, format) {
                        return false;
                    }
                    i += 1;
                }
                self.get_next_number(&mut i, &mut j);
                if self.set_type == NUMBERFORMAT_FRACTION
                    && self.sign != 0
                    && self.neg_check == 0
                    && self.scanned_type == NUMBERFORMAT_UNDEFINED
                    && self.dec_pos == 0
                    && is_dec(self, i)
                {
                    self.scanned_type = NUMBERFORMAT_FRACTION;
                    self.matched_all &= !MATCHED_VIRGIN;
                    return true;
                }
                if i < self.n_strings() {
                    let st = self.strs[i].clone();
                    if !self.scan_end_string(&st, format) {
                        return false;
                    }
                }
            }
            2 => {
                if !self.get_next_number(&mut i, &mut j) {
                    let st = self.strs[i].clone();
                    if !self.scan_start_string(&st, format) {
                        return false;
                    }
                    i += 1;
                }
                self.get_next_number(&mut i, &mut j);
                let st = self.strs[i].clone();
                if !self.scan_mid_string(&st, i, format) {
                    return false;
                }
                i += 1;
                self.get_next_number(&mut i, &mut j);
                if i < self.n_strings() {
                    let st = self.strs[i].clone();
                    if !self.scan_end_string(&st, format) {
                        return false;
                    }
                }
                if self.fraction_after_numbers() {
                    return true;
                }
            }
            3 => {
                if !self.get_next_number(&mut i, &mut j) {
                    let st = self.strs[i].clone();
                    if !self.scan_start_string(&st, format) {
                        return false;
                    }
                    i += 1;
                    if self.dec_pos == 1 {
                        return false;
                    }
                }
                self.get_next_number(&mut i, &mut j);
                let st = self.strs[i].clone();
                if !self.scan_mid_string(&st, i, format) {
                    return false;
                }
                i += 1;
                if self.scanned_type == NUMBERFORMAT_SCIENTIFIC {
                    return false;
                }
                self.get_next_number(&mut i, &mut j);
                let st = self.strs[i].clone();
                if !self.scan_mid_string(&st, i, format) {
                    return false;
                }
                i += 1;
                self.get_next_number(&mut i, &mut j);
                if i < self.n_strings() {
                    let st = self.strs[i].clone();
                    if !self.scan_end_string(&st, format) {
                        return false;
                    }
                }
                if self.fraction_after_numbers() {
                    return true;
                }
                if self.scanned_type == NUMBERFORMAT_FRACTION && self.dec_pos != 0 {
                    return false;
                }
            }
            _ => {
                if !self.get_next_number(&mut i, &mut j) {
                    let st = self.strs[i].clone();
                    if !self.scan_start_string(&st, format) {
                        return false;
                    }
                    i += 1;
                    if self.dec_pos == 1 {
                        return false;
                    }
                }
                self.get_next_number(&mut i, &mut j);
                let st = self.strs[i].clone();
                if !self.scan_mid_string(&st, i, format) {
                    return false;
                }
                i += 1;
                let mut th_old = 10;
                while th_old != self.thousand && j < self.n_nums() - 1 {
                    th_old = self.thousand;
                    if self.scanned_type == NUMBERFORMAT_SCIENTIFIC {
                        return false;
                    }
                    self.get_next_number(&mut i, &mut j);
                    if i < self.n_strings() {
                        let st = self.strs[i].clone();
                        if !self.scan_mid_string(&st, i, format) {
                            return false;
                        }
                    }
                    i += 1;
                }
                if matches!(
                    self.scanned_type,
                    NUMBERFORMAT_DATE | NUMBERFORMAT_TIME | NUMBERFORMAT_UNDEFINED
                ) {
                    let first = j; // AOO's `k`: the end is fixed when the loop starts
                    for _ in first..self.n_nums() - 1 {
                        if self.scanned_type == NUMBERFORMAT_SCIENTIFIC {
                            return false;
                        }
                        self.get_next_number(&mut i, &mut j);
                        if i < self.n_strings() {
                            let st = self.strs[i].clone();
                            if !self.scan_mid_string(&st, i, format) {
                                return false;
                            }
                        }
                        i += 1;
                    }
                }
                self.get_next_number(&mut i, &mut j);
                if i < self.n_strings() {
                    let st = self.strs[i].clone();
                    if !self.scan_end_string(&st, format) {
                        return false;
                    }
                }
                if self.fraction_after_numbers() {
                    return true;
                }
                if self.scanned_type == NUMBERFORMAT_FRACTION && self.dec_pos != 0 {
                    return false;
                }
            }
        }

        if self.scanned_type == NUMBERFORMAT_UNDEFINED {
            self.matched_all &= !MATCHED_VIRGIN;
            let did_match = self.matched_all != 0;
            if self.matched_all != 0 && !self.count_matches(format) {
                self.matched_all = 0;
            }
            if self.matched_all != 0 {
                self.scanned_type = self.set_type;
            } else if did_match {
                return false;
            } else {
                self.scanned_type = NUMBERFORMAT_NUMBER;
            }
        } else if self.scanned_type == NUMBERFORMAT_DATE {
            // The very relaxed date input checks may interfere with a preset format.
            self.matched_all &= !MATCHED_VIRGIN;
            let was_return = self.matched_all & MATCHED_USED_AS_RETURN != 0;
            if self.matched_all != 0 && !self.count_matches(format) {
                self.matched_all = 0;
            }
            if self.matched_all != 0 {
                self.scanned_type = self.set_type;
            } else if was_return {
                return false;
            }
        } else {
            self.matched_all = 0;
        }
        true
    }

    /// `-1,200.` as a fraction when the preset type is one.
    fn fraction_after_numbers(&mut self) -> bool {
        if self.set_type == NUMBERFORMAT_FRACTION
            && self.neg_check == 0
            && self.scanned_type == NUMBERFORMAT_UNDEFINED
            && (self.dec_pos == 0 || self.dec_pos == 3)
        {
            self.scanned_type = NUMBERFORMAT_FRACTION;
            self.matched_all &= !MATCHED_VIRGIN;
            return true;
        }
        false
    }

    fn count_matches(&self, format: Option<&NumberFormat>) -> bool {
        format.is_some_and(|f| {
            f.num_for_string_element_count_equal(self.string_scan_num_for, self.n_strings(), self.n_nums())
        })
    }

    /// `IsNumberFormat`: the value of `input`, with `set_type` the type of the cell's format
    /// and `format` the format to match against.
    pub(crate) fn recognize(
        &mut self,
        input: &str,
        set_type: i16,
        format: Option<&NumberFormat>,
    ) -> Option<Recognized> {
        self.set_type = set_type;
        let len = input.encode_utf16().count();
        let mut res = if len == 0 || len > 308 {
            false
        } else {
            let mut s = upper(input);
            transform_input(&mut s);
            self.main(&s, format)
        };
        let n_nums = self.n_nums();
        if res {
            if self.neg_check != 0
                || (self.sign != 0 && matches!(self.scanned_type, NUMBERFORMAT_DATE | NUMBERFORMAT_DATETIME))
            {
                res = false;
            } else {
                res = match self.scanned_type {
                    NUMBERFORMAT_PERCENT | NUMBERFORMAT_CURRENCY | NUMBERFORMAT_NUMBER => {
                        if self.matched_all != 0 {
                            self.thousand = n_nums - 1;
                            true
                        } else {
                            match self.dec_pos {
                                1 => n_nums == 1,
                                2 => n_nums == self.thousand + 2,
                                _ => n_nums == self.thousand + 1,
                            }
                        }
                    }
                    NUMBERFORMAT_SCIENTIFIC => match self.dec_pos {
                        1 => n_nums == 2,
                        2 => n_nums == self.thousand + 3,
                        _ => n_nums == self.thousand + 2,
                    },
                    NUMBERFORMAT_DATE => n_nums <= if self.month != 0 { 2 } else { 3 },
                    NUMBERFORMAT_TIME => n_nums <= if self.dec_pos != 0 { 4 } else { 3 },
                    NUMBERFORMAT_DATETIME => {
                        let max = if self.month != 0 { 5 } else { 6 } + usize::from(self.dec_pos != 0);
                        n_nums <= max
                    }
                    _ => true,
                };
            }
        }
        if !res {
            return None;
        }
        let mut typ = self.scanned_type;
        let mut value;
        match self.scanned_type {
            NUMBERFORMAT_LOGICAL => match self.logical {
                1 => value = 1.0,
                -1 => value = 0.0,
                _ => return None,
            },
            NUMBERFORMAT_PERCENT
            | NUMBERFORMAT_CURRENCY
            | NUMBERFORMAT_NUMBER
            | NUMBERFORMAT_SCIENTIFIC
            | NUMBERFORMAT_DEFINED => {
                let mut r: Vec<char> = if self.dec_pos == 1 {
                    vec!['0', '.']
                } else {
                    Vec::new()
                };
                let mut k = 0;
                while k <= self.thousand {
                    r.extend_from_slice(self.num(k));
                    k += 1;
                }
                if self.dec_pos == 2 && k < n_nums {
                    r.push('.');
                    let stop = if self.scanned_type == NUMBERFORMAT_SCIENTIFIC {
                        n_nums - 1
                    } else {
                        n_nums
                    };
                    while k < stop {
                        r.extend_from_slice(self.num(k));
                        k += 1;
                    }
                }
                if self.scanned_type != NUMBERFORMAT_SCIENTIFIC {
                    value = string_to_double(&r, false);
                } else {
                    r.push('E');
                    if self.e_sign == -1 {
                        r.push('-');
                    }
                    r.extend_from_slice(self.num(n_nums - 1));
                    let (v, status, _) = math::string_to_double(&r, '.', ',');
                    if status == ConversionStatus::OutOfRange {
                        let v = if self.e_sign == -1 { 0.0 } else { f64::MAX };
                        return Some(self.result(v, NUMBERFORMAT_TEXT));
                    }
                    value = v;
                }
                self.apply_string_sign();
                if self.sign < 0 {
                    value = -value;
                }
                if self.scanned_type == NUMBERFORMAT_PERCENT {
                    value /= 100.0;
                }
            }
            NUMBERFORMAT_FRACTION => {
                if n_nums == 1 {
                    value = string_to_double(self.num(0), false);
                } else if n_nums == 2 {
                    if self.thousand == 1 {
                        let mut r = self.num(0).to_vec();
                        r.extend_from_slice(self.num(1));
                        value = string_to_double(&r, false);
                    } else {
                        let den = string_to_double(self.num(1), false);
                        if den == 0.0 {
                            return None;
                        }
                        value = string_to_double(self.num(0), false) / den;
                    }
                } else {
                    let mut k = 1;
                    let mut r = self.num(0).to_vec();
                    if self.thousand > 0 {
                        k = 1;
                        while k <= self.thousand {
                            r.extend_from_slice(self.num(k));
                            k += 1;
                        }
                    }
                    value = string_to_double(&r, false);
                    if k == n_nums - 2 {
                        let den = string_to_double(self.num(k + 1), false);
                        if den == 0.0 {
                            return None;
                        }
                        value += string_to_double(self.num(k), false) / den;
                    }
                }
                self.apply_string_sign();
                if self.sign < 0 {
                    value = -value;
                }
            }
            NUMBERFORMAT_TIME => {
                value = self.time_ref(0, n_nums);
                if self.sign < 0 {
                    value = -value;
                }
            }
            NUMBERFORMAT_DATE => {
                let mut counter = 0;
                value = self.date_ref(&mut counter, format)?;
            }
            NUMBERFORMAT_DATETIME => {
                let mut counter = 0;
                value = self.date_ref(&mut counter, format)?;
                value += self.time_ref(counter, n_nums - counter);
            }
            _ => value = 0.0,
        }
        if value < -f64::MAX {
            value = -f64::MAX;
            typ = NUMBERFORMAT_TEXT;
        } else if value > f64::MAX {
            value = f64::MAX;
            typ = NUMBERFORMAT_TEXT;
        }
        Some(self.result(value, typ))
    }

    fn apply_string_sign(&mut self) {
        if self.string_scan_sign != 0 {
            if self.sign != 0 {
                self.sign *= self.string_scan_sign;
            } else {
                self.sign = self.string_scan_sign;
            }
        }
    }

    fn result(&self, value: f64, typ: i16) -> Recognized {
        Recognized {
            value,
            typ,
            dec_pos: self.dec_pos,
            nums: self.n_nums() as u16,
        }
    }
}

/// A Gregorian calendar with fields set one by one, as `CalendarWrapper::setValue` and
/// `isValid` use it: the month from 0.
struct Cal {
    year: i64,
    month: i64,
    day: i64,
}

impl Cal {
    /// `isValid`: whether the fields name a real day; ICU would move an impossible one.
    fn valid(&self) -> bool {
        if self.year < 1 || !(0..12).contains(&self.month) || self.day < 1 {
            return false;
        }
        let m = self.month as u32 + 1;
        if self.day > i64::from(calendar::days_in_month(self.year, m)) {
            return false;
        }
        // The days the Gregorian reform skipped.
        !(self.year == 1582 && m == 10 && (5..15).contains(&self.day))
    }
}
