//! Format code scanning: a port of `ImpSvNumberformatScan` (`svl/source/numbers/zforscan.cxx`)
//! without its conversion mode.
//!
//! [`Scanner::scan_format`] splits one subformat into symbols, works out the format type and
//! rewrites the symbols for output, as `ScanFormat` does. Positions count characters; an error
//! is reported as a non-zero position, and, as in AOO, an error found at position 0 passes.

use crate::keywords::*;
use crate::types::*;
use rso_i18n::localedata::LocaleData;

const NF_MAX_FORMAT_SYMBOLS: usize = 100;
/// `FLAG_STANDARD_IN_FORMAT`: `n_thousand` of a subformat that contains General.
pub const FLAG_STANDARD_IN_FORMAT: u16 = 1000;
const NBSP: char = '\u{a0}';

/// What a scan leaves for the format: `ImpSvNumberformatInfo`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FormatInfo {
    pub strs: Vec<String>,
    pub types: Vec<i16>,
    pub scanned_type: i16,
    pub thousand: bool,
    pub n_thousand: u16,
    pub cnt_pre: u16,
    pub cnt_post: u16,
    pub cnt_exp: u16,
}

fn first(s: &str) -> char {
    s.chars().next().unwrap_or('\0')
}

fn clen(s: &str) -> usize {
    s.chars().count()
}

fn equals_char(s: &str, c: char) -> bool {
    let mut it = s.chars();
    it.next() == Some(c) && it.next().is_none()
}

/// Upper case that keeps one character per character, so positions stay aligned.
fn upper_chars(s: &[char]) -> Vec<char> {
    s.iter()
        .map(|&c| {
            let mut u = c.to_uppercase();
            match (u.next(), u.next()) {
                (Some(x), None) => x,
                _ => c,
            }
        })
        .collect()
}

fn starts_with(hay: &[char], needle: &str) -> bool {
    if needle.is_empty() {
        return false; // String::Search of an empty string finds nothing
    }
    let mut i = 0;
    for c in needle.chars() {
        if hay.get(i) != Some(&c) {
            return false;
        }
        i += 1;
    }
    true
}

fn find_from(hay: &[char], needle: &[char], from: usize) -> Option<usize> {
    if needle.is_empty() || needle.len() > hay.len() {
        return None;
    }
    (from..=hay.len() - needle.len()).find(|&p| hay[p..p + needle.len()] == *needle)
}

/// `SvNumberformat::IsInQuote` with the default quote `"`, no escape inside and `\` outside.
pub(crate) fn is_in_quote(s: &[char], pos: usize) -> bool {
    if pos >= s.len() {
        return false;
    }
    let mut quoted = false;
    for p in 0..=pos {
        if s[p] == '"' {
            if p == 0 {
                quoted = true;
            } else if quoted {
                // cEscIn is '\0'
                if s[p - 1] != '\0' {
                    quoted = false;
                }
            } else if s[p - 1] != '\\' {
                quoted = true;
            }
        }
    }
    quoted
}

/// `SvNumberformat::GetQuoteEnd`.
pub(crate) fn quote_end(s: &[char], pos: usize) -> Option<usize> {
    if pos >= s.len() {
        return None;
    }
    if !is_in_quote(s, pos) {
        return if s[pos] == '"' { Some(pos) } else { None };
    }
    for p in pos..s.len() {
        if s[p] == '"' && p > 0 && s[p - 1] != '\0' {
            return Some(p);
        }
    }
    Some(s.len())
}

/// `ImpSvNumberformatScan::RemoveQuotes`.
pub(crate) fn remove_quotes(s: &mut String) -> usize {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() > 1 {
        if chars[0] == '"' && chars[chars.len() - 1] == '"' {
            *s = chars[1..chars.len() - 1].iter().collect();
            return 2;
        } else if chars[0] == '\\' {
            *s = chars[1..].iter().collect();
            return 1;
        }
    }
    0
}

/// The scanner of one locale.
pub struct Scanner<'a> {
    pub loc: &'static LocaleData,
    pub kw: &'a Keywords,
    dec_sep: String,
    thou_sep: String,
    date_sep: String,
    time_sep: String,
    time100_sep: String,

    strs: Vec<String>,
    types: Vec<i16>,
    anz: usize,
    anz_res: usize,
    pub scanned_type: i16,
    /// `nRepPos`, set by `*`.
    pub rep_pos: usize,
    exp: bool,
    thousand: bool,
    n_thousand: u16,
    dec_sep_seen: bool,
    dec_pos: isize,
    exp_pos: usize,
    blank_pos: usize,
    cnt_pre: u16,
    cnt_post: u16,
    cnt_exp: u16,
    frac: bool,
    blank: bool,
    /// `nNatNumModifier`: 1 after scanning a Thai `T` code.
    pub natnum: u16,
    curr_pos: Option<usize>,
}

impl<'a> Scanner<'a> {
    pub fn new(loc: &'static LocaleData, kw: &'a Keywords) -> Self {
        Scanner {
            loc,
            kw,
            dec_sep: loc.decimal_sep.to_string(),
            thou_sep: loc.thousand_sep.to_string(),
            date_sep: loc.date_sep.to_string(),
            time_sep: loc.time_sep.to_string(),
            time100_sep: loc.time100sec_sep.to_string(),
            strs: Vec::new(),
            types: Vec::new(),
            anz: 0,
            anz_res: 0,
            scanned_type: NUMBERFORMAT_UNDEFINED,
            rep_pos: 0,
            exp: false,
            thousand: false,
            n_thousand: 0,
            dec_sep_seen: false,
            dec_pos: -1,
            exp_pos: usize::MAX,
            blank_pos: usize::MAX,
            cnt_pre: 0,
            cnt_post: 0,
            cnt_exp: 0,
            frac: false,
            blank: false,
            natnum: 0,
            curr_pos: None,
        }
    }

    /// `GetNumThousandSep`.
    pub fn thousand_sep(&self) -> &str {
        &self.thou_sep
    }

    /// `GetNumDecimalSep`.
    pub fn decimal_sep(&self) -> &str {
        &self.dec_sep
    }

    fn reset(&mut self) {
        self.anz = 0;
        self.anz_res = 0;
        self.strs.clear();
        self.types.clear();
        self.scanned_type = NUMBERFORMAT_UNDEFINED;
        self.rep_pos = 0;
        self.exp = false;
        self.thousand = false;
        self.n_thousand = 0;
        self.dec_sep_seen = false;
        self.dec_pos = -1;
        self.exp_pos = usize::MAX;
        self.blank_pos = usize::MAX;
        self.cnt_pre = 0;
        self.cnt_post = 0;
        self.cnt_exp = 0;
        self.frac = false;
        self.blank = false;
        self.natnum = 0;
    }

    fn s(&self, i: usize) -> &str {
        self.strs.get(i).map(String::as_str).unwrap_or("")
    }


    fn c0(&self, i: usize) -> char {
        first(self.s(i))
    }

    /// `GetColor`: the color of a `[…]` word, rewriting `s` to its keyword. `None` if it is
    /// not a color. The result is `0xRRGGBB`; `COLOR n` gives user color `n` (1 to 64), which
    /// output does not need, as `Some(u32::MAX)`.
    pub fn get_color(&self, s: &mut String) -> Option<u32> {
        let up = upper(s);
        let mut i = (0..10)
            .find(|&i| up == self.kw.get(NF_KEY_FIRSTCOLOR + i as i16))
            .unwrap_or(10);
        if i >= 10 {
            if let Some(j) = ENGLISH_COLORS.iter().position(|c| *c == up) {
                i = j;
            }
        }
        if i >= 10 {
            let color_word = self.kw.get(NF_KEY_COLOR);
            let upc: Vec<char> = up.chars().collect();
            // String::Match: length of the common prefix, or STRING_MATCH when equal
            let m = upc
                .iter()
                .zip(color_word.chars())
                .take_while(|(a, b)| **a == *b)
                .count();
            let n_pos = if m == upc.len() && m == clen(color_word) { usize::MAX } else { m };
            if n_pos > 0 && n_pos != usize::MAX {
                let rest: String = s.chars().skip(n_pos).collect();
                *s = format!("{}{}", color_word, rest.trim_matches(' '));
                let rest_up: String = upc[n_pos..].iter().collect::<String>();
                let rest_up = rest_up.trim_matches(' ');
                if !rest_up.is_empty() && rest_up.chars().all(|c| c.is_ascii_digit()) {
                    let n: i64 = rest_up.parse().unwrap_or(0);
                    if n > 0 && n <= 64 {
                        return Some(u32::MAX);
                    }
                }
            }
            None
        } else {
            *s = self.kw.get(NF_KEY_FIRSTCOLOR + i as i16).to_string();
            Some(STANDARD_COLORS[i])
        }
    }

    /// `GetKeyWord`: the keyword `s[pos..]` starts with, or 0.
    pub fn get_key_word(&self, s: &[char], pos: usize) -> i16 {
        let up = upper_chars(&s[pos.min(s.len())..]);
        let kw = self.kw;
        if starts_with(&up, kw.get(NF_KEY_GENERAL)) {
            return NF_KEY_GENERAL;
        }
        let mut i = NF_KEYWORD_ENTRIES_COUNT as i16 - 1;
        let mut found = false;
        while i > NF_KEY_LASTKEYWORD_SO5 {
            found = starts_with(&up, kw.get(i));
            if found {
                break;
            }
            i -= 1;
        }
        if !found {
            i = NF_KEY_LASTKEYWORD;
            while i > 0 && !starts_with(&up, kw.get(i)) {
                i -= 1;
            }
            let up_s: String = up.iter().collect();
            if i > NF_KEY_LASTOLDKEYWORD && up_s != kw.get(i) {
                let mut j = i - 1;
                while j > 0 && !starts_with(&up, kw.get(j)) {
                    j -= 1;
                }
                if j != 0 && clen(kw.get(j)) > clen(kw.get(i)) {
                    return j;
                }
            }
        }
        i
    }

    fn is_letter(c: char) -> bool {
        c.is_alphabetic()
    }

    /// `Next_Symbol`.
    fn next_symbol(&mut self, s: &[char], pos: &mut usize, sym: &mut String) -> i16 {
        #[derive(PartialEq)]
        enum St {
            Stop,
            Start,
            GetChar,
            GetString,
            GetWord,
            GetStar,
            GetBlank,
        }
        let start = *pos;
        let mut ty: i16 = 0;
        let mut st = St::Start;
        sym.clear();
        let at = |p: usize| s.get(p).copied().unwrap_or('\0');
        let cur: Vec<char> = self.kw.cur_string.chars().collect();
        while *pos < s.len() && st != St::Stop {
            let c = s[*pos];
            *pos += 1;
            match st {
                St::Start => {
                    if self.curr_pos.is_some()
                        && cur.len() > 1
                        && *pos - 1 + cur.len() <= s.len()
                        && !(*pos > 1 && s[*pos - 2] == '[')
                    {
                        let test = upper_chars(&s[*pos - 1..*pos - 1 + cur.len()]);
                        if test == cur {
                            *pos -= 1;
                            *sym = s[*pos..*pos + cur.len()].iter().collect();
                            *pos += cur.len();
                            return SYM_STRING;
                        }
                    }
                    match c {
                        '#' | '0' | '?' | '%' | '@' | '[' | ']' | ',' | '.' | '/' | '\'' | ' '
                        | ':' | '-' => {
                            ty = SYM_DEL;
                            sym.push(c);
                            st = St::Stop;
                        }
                        '*' => {
                            ty = SYM_STAR;
                            sym.push(c);
                            st = St::GetStar;
                        }
                        '_' => {
                            ty = SYM_BLANK;
                            sym.push(c);
                            st = St::GetBlank;
                        }
                        '"' => {
                            ty = SYM_STRING;
                            st = St::GetString;
                            sym.push(c);
                        }
                        '\\' => {
                            ty = SYM_STRING;
                            st = St::GetChar;
                            sym.push(c);
                        }
                        '$' | '+' | '(' | ')' => {
                            ty = SYM_STRING;
                            st = St::Stop;
                            sym.push(c);
                        }
                        _ => {
                            if equals_char(&self.dec_sep, c)
                                || equals_char(&self.thou_sep, c)
                                || equals_char(&self.date_sep, c)
                                || equals_char(&self.time_sep, c)
                                || equals_char(&self.time100_sep, c)
                            {
                                ty = SYM_DEL;
                                sym.push(c);
                                st = St::Stop;
                            } else if Self::is_letter(c) {
                                let tmp = self.get_key_word(s, *pos - 1);
                                if tmp != 0 {
                                    let mut currency = false;
                                    if self.curr_pos.is_some()
                                        && *pos - 1 + cur.len() <= s.len()
                                        && starts_with(&cur, self.kw.get(tmp))
                                    {
                                        let test = upper_chars(&s[*pos - 1..*pos - 1 + cur.len()]);
                                        if test == cur {
                                            currency = true;
                                        }
                                    }
                                    if currency {
                                        st = St::GetWord;
                                        sym.push(c);
                                    } else {
                                        ty = tmp;
                                        let n = clen(self.kw.get(ty));
                                        *sym = s[*pos - 1..(*pos - 1 + n).min(s.len())]
                                            .iter()
                                            .collect();
                                        if ty == NF_KEY_E || self.kw.is_ambiguous_e(ty) {
                                            let next = at(*pos);
                                            match next {
                                                '+' | '-' => {
                                                    sym.push(next);
                                                    ty = NF_KEY_E;
                                                    *pos += 1;
                                                }
                                                '0' | '#' => ty = NF_KEY_E,
                                                _ => {}
                                            }
                                        }
                                        *pos -= 1;
                                        *pos += n;
                                        st = St::Stop;
                                    }
                                } else {
                                    st = St::GetWord;
                                    sym.push(c);
                                }
                            } else {
                                ty = SYM_STRING;
                                st = St::Stop;
                                sym.push(c);
                            }
                        }
                    }
                }
                St::GetChar => {
                    sym.push(c);
                    st = St::Stop;
                }
                St::GetString => {
                    if c == '"' {
                        st = St::Stop;
                    }
                    sym.push(c);
                }
                St::GetWord => {
                    if Self::is_letter(c) {
                        let tmp = self.get_key_word(s, *pos - 1);
                        if tmp != 0 {
                            ty = SYM_STRING;
                            st = St::Stop;
                            *pos -= 1;
                        } else {
                            sym.push(c);
                        }
                    } else {
                        let mut dont_stop = false;
                        if c == '/' {
                            let next = at(*pos);
                            if next == 'P' || next == 'p' {
                                let sc: Vec<char> = sym.chars().collect();
                                let n = sc.len();
                                if n >= 1
                                    && (sc[0] == 'A' || sc[0] == 'a')
                                    && (n == 1
                                        || (n == 2
                                            && (sc[1] == 'M' || sc[1] == 'm')
                                            && (at(*pos + 1) == 'M' || at(*pos + 1) == 'm')))
                                {
                                    sym.push(c);
                                    dont_stop = true;
                                }
                            }
                        }
                        if st != St::Stop && !dont_stop {
                            st = St::Stop;
                            *pos -= 1;
                            ty = SYM_STRING;
                        }
                    }
                }
                St::GetStar => {
                    st = St::Stop;
                    sym.push(c);
                    self.rep_pos = (*pos - start) - 1;
                }
                St::GetBlank => {
                    st = St::Stop;
                    sym.push(c);
                }
                St::Stop => {}
            }
        }
        if st == St::GetWord {
            ty = SYM_STRING;
        }
        ty
    }

    /// `Symbol_Division`.
    fn symbol_division(&mut self, s: &[char]) -> usize {
        self.curr_pos = None;
        let up = upper_chars(s);
        let cur: Vec<char> = self.kw.cur_string.chars().collect();
        let mut cpos = Some(0usize);
        while let Some(from) = cpos {
            cpos = find_from(&up, &cur, from);
            if let Some(p) = cpos {
                match quote_end(&up, p) {
                    None => {
                        if p == 0 || (up[p - 1] != '"' && up[p - 1] != '\\') {
                            self.curr_pos = Some(p);
                            cpos = None;
                        } else {
                            cpos = Some(p + 1);
                        }
                    }
                    Some(q) => cpos = Some(q + 1),
                }
            }
        }
        self.reset();
        let mut star = false;
        let mut pos = 0;
        while pos < s.len() && self.anz < NF_MAX_FORMAT_SYMBOLS {
            let mut sym = String::new();
            let ty = self.next_symbol(s, &mut pos, &mut sym);
            self.strs.push(sym);
            self.types.push(ty);
            if ty == SYM_STAR {
                if star {
                    return pos;
                }
                star = true;
            }
            self.anz += 1;
        }
        0
    }

    fn skip_strings(&self, i: &mut usize, pos: &mut usize) {
        while *i < self.anz && matches!(self.types[*i], SYM_STRING | SYM_BLANK | SYM_STAR) {
            *pos += clen(&self.strs[*i]);
            *i += 1;
        }
    }

    fn previous_keyword(&self, i: usize) -> i16 {
        if i > 0 && i < self.anz {
            let mut i = i - 1;
            while i > 0 && self.types[i] <= 0 {
                i -= 1;
            }
            if self.types[i] > 0 {
                return self.types[i];
            }
        }
        0
    }

    fn next_keyword(&self, i: usize) -> i16 {
        if i + 1 < self.anz {
            let mut i = i + 1;
            while i + 1 < self.anz && self.types[i] <= 0 {
                i += 1;
            }
            if self.types[i] > 0 {
                return self.types[i];
            }
        }
        0
    }

    fn previous_type(&self, i: usize) -> i16 {
        if i > 0 && i < self.anz {
            let mut i = i;
            loop {
                i -= 1;
                if !(i > 0 && self.types[i] == SYM_EMPTY) {
                    break;
                }
            }
            return self.types[i];
        }
        0
    }

    fn previous_char(&self, i: usize) -> char {
        let mut res = ' ';
        if i > 0 && i < self.anz {
            let mut i = i - 1;
            while i > 0 && matches!(self.types[i], SYM_EMPTY | SYM_STRING | SYM_STAR | SYM_BLANK) {
                i -= 1;
            }
            if let Some(c) = self.strs[i].chars().last() {
                res = c;
            }
        }
        res
    }

    fn next_char(&self, i: usize) -> char {
        let mut res = ' ';
        if i + 1 < self.anz {
            let mut i = i + 1;
            while i + 1 < self.anz
                && matches!(self.types[i], SYM_EMPTY | SYM_STRING | SYM_STAR | SYM_BLANK)
            {
                i += 1;
            }
            if let Some(c) = self.strs[i].chars().next() {
                res = c;
            }
        }
        res
    }

    fn is_last_blank_before_frac(&self, i: usize) -> bool {
        let mut res = true;
        if i + 1 < self.anz {
            let mut stop = false;
            let mut i = i + 1;
            while i + 1 < self.anz && !stop {
                i += 1;
                if self.types[i] == SYM_DEL && self.c0(i) == '/' {
                    stop = true;
                } else if self.types[i] == SYM_DEL && self.c0(i) == ' ' {
                    res = false;
                }
            }
            if !stop {
                res = false;
            }
        } else {
            res = false;
        }
        res
    }

    fn is_100sec_zero(&self, i: usize, had_dec_sep: bool) -> bool {
        let pre = self.previous_keyword(i);
        (pre == NF_KEY_S || pre == NF_KEY_SS)
            && (had_dec_sep || (i > 0 && self.types[i - 1] == SYM_STRING))
    }

    /// `ScanType`.
    fn scan_type(&mut self) -> usize {
        let mut pos = 0;
        let mut i = 0;
        let mut match_bracket = false;
        let mut have_general = false;
        self.skip_strings(&mut i, &mut pos);
        while i < self.anz {
            let new_type;
            if self.types[i] > 0 {
                new_type = match self.types[i] {
                    NF_KEY_E => NUMBERFORMAT_SCIENTIFIC,
                    NF_KEY_AMPM | NF_KEY_AP | NF_KEY_H | NF_KEY_HH | NF_KEY_S | NF_KEY_SS => {
                        NUMBERFORMAT_TIME
                    }
                    NF_KEY_M | NF_KEY_MM => {
                        let pre = self.previous_keyword(i);
                        let nex = self.next_keyword(i);
                        let c = self.previous_char(i);
                        if pre == NF_KEY_H
                            || pre == NF_KEY_HH
                            || nex == NF_KEY_S
                            || nex == NF_KEY_SS
                            || c == '['
                        {
                            self.types[i] -= 2;
                            NUMBERFORMAT_TIME
                        } else {
                            NUMBERFORMAT_DATE
                        }
                    }
                    NF_KEY_MMM | NF_KEY_MMMM | NF_KEY_MMMMM | NF_KEY_Q | NF_KEY_QQ | NF_KEY_D
                    | NF_KEY_DD | NF_KEY_DDD | NF_KEY_DDDD | NF_KEY_YY | NF_KEY_YYYY | NF_KEY_NN
                    | NF_KEY_NNN | NF_KEY_NNNN | NF_KEY_WW | NF_KEY_AAA | NF_KEY_AAAA | NF_KEY_EC
                    | NF_KEY_EEC | NF_KEY_G | NF_KEY_GG | NF_KEY_GGG | NF_KEY_R | NF_KEY_RR => {
                        NUMBERFORMAT_DATE
                    }
                    NF_KEY_CCC => NUMBERFORMAT_CURRENCY,
                    NF_KEY_GENERAL => {
                        have_general = true;
                        NUMBERFORMAT_NUMBER
                    }
                    _ => NUMBERFORMAT_UNDEFINED,
                };
            } else {
                new_type = match self.c0(i) {
                    '#' | '?' => NUMBERFORMAT_NUMBER,
                    '0' => {
                        if self.scanned_type & NUMBERFORMAT_TIME == NUMBERFORMAT_TIME {
                            if self.is_100sec_zero(i, self.dec_sep_seen) {
                                self.dec_sep_seen = true;
                                NUMBERFORMAT_TIME
                            } else {
                                return pos;
                            }
                        } else {
                            NUMBERFORMAT_NUMBER
                        }
                    }
                    '%' => NUMBERFORMAT_PERCENT,
                    '/' => NUMBERFORMAT_FRACTION,
                    '[' => {
                        if i + 1 < self.anz && self.types[i + 1] == SYM_STRING && self.c0(i + 1) == '$'
                        {
                            match_bracket = true;
                            NUMBERFORMAT_CURRENCY
                        } else if i + 1 < self.anz
                            && self.types[i + 1] == SYM_STRING
                            && self.c0(i + 1) == '~'
                        {
                            match_bracket = true;
                            NUMBERFORMAT_DATE
                        } else {
                            let nex = self.next_keyword(i);
                            if matches!(
                                nex,
                                NF_KEY_H | NF_KEY_HH | NF_KEY_M | NF_KEY_MM | NF_KEY_S | NF_KEY_SS
                            ) {
                                NUMBERFORMAT_TIME
                            } else {
                                return pos;
                            }
                        }
                    }
                    '@' => NUMBERFORMAT_TEXT,
                    _ => {
                        if self.strs[i] == self.time100_sep {
                            self.dec_sep_seen = true;
                        }
                        NUMBERFORMAT_UNDEFINED
                    }
                };
            }
            if self.scanned_type == NUMBERFORMAT_UNDEFINED {
                self.scanned_type = new_type;
            } else if self.scanned_type == NUMBERFORMAT_TEXT || new_type == NUMBERFORMAT_TEXT {
                self.scanned_type = NUMBERFORMAT_TEXT;
            } else if new_type == NUMBERFORMAT_UNDEFINED {
            } else if self.scanned_type != new_type {
                let cur = self.curr_pos.is_some();
                let si = self.strs[i].clone();
                match self.scanned_type {
                    NUMBERFORMAT_DATE => match new_type {
                        NUMBERFORMAT_TIME => self.scanned_type = NUMBERFORMAT_DATETIME,
                        NUMBERFORMAT_FRACTION => {}
                        _ => {
                            if cur {
                                self.scanned_type = NUMBERFORMAT_UNDEFINED;
                            } else if si != self.date_sep {
                                return pos;
                            }
                        }
                    },
                    NUMBERFORMAT_TIME => match new_type {
                        NUMBERFORMAT_DATE => self.scanned_type = NUMBERFORMAT_DATETIME,
                        NUMBERFORMAT_FRACTION => {}
                        _ => {
                            if cur {
                                self.scanned_type = NUMBERFORMAT_UNDEFINED;
                            } else if si != self.time_sep {
                                return pos;
                            }
                        }
                    },
                    NUMBERFORMAT_DATETIME => match new_type {
                        NUMBERFORMAT_TIME | NUMBERFORMAT_DATE | NUMBERFORMAT_FRACTION => {}
                        _ => {
                            if cur {
                                self.scanned_type = NUMBERFORMAT_UNDEFINED;
                            } else if si != self.date_sep && si != self.time_sep {
                                return pos;
                            }
                        }
                    },
                    NUMBERFORMAT_PERCENT | NUMBERFORMAT_SCIENTIFIC | NUMBERFORMAT_FRACTION => {
                        if new_type != NUMBERFORMAT_NUMBER {
                            return pos;
                        }
                    }
                    NUMBERFORMAT_NUMBER => match new_type {
                        NUMBERFORMAT_SCIENTIFIC
                        | NUMBERFORMAT_PERCENT
                        | NUMBERFORMAT_FRACTION
                        | NUMBERFORMAT_CURRENCY => self.scanned_type = new_type,
                        _ => {
                            if cur {
                                self.scanned_type = NUMBERFORMAT_UNDEFINED;
                            } else {
                                return pos;
                            }
                        }
                    },
                    _ => {}
                }
            }
            pos += clen(&self.strs[i]);
            i += 1;
            if match_bracket {
                while match_bracket && i < self.anz {
                    if self.types[i] == SYM_DEL && self.c0(i) == ']' {
                        match_bracket = false;
                    } else {
                        self.types[i] = SYM_STRING;
                    }
                    pos += clen(&self.strs[i]);
                    i += 1;
                }
                if match_bracket {
                    return pos;
                }
            }
            self.skip_strings(&mut i, &mut pos);
        }
        if (self.scanned_type == NUMBERFORMAT_NUMBER || self.scanned_type == NUMBERFORMAT_UNDEFINED)
            && self.curr_pos.is_some()
            && !have_general
        {
            self.scanned_type = NUMBERFORMAT_CURRENCY;
        }
        if self.scanned_type == NUMBERFORMAT_UNDEFINED {
            self.scanned_type = NUMBERFORMAT_DEFINED;
        }
        0
    }

    /// `InsertSymbol`.
    fn insert_symbol(&mut self, pos: &mut usize, ty: i16, s: &str) -> bool {
        if self.anz >= NF_MAX_FORMAT_SYMBOLS || *pos > self.anz {
            return false;
        }
        self.anz_res += 1;
        if *pos > 0 && self.types[*pos - 1] == SYM_EMPTY {
            *pos -= 1;
            self.types[*pos] = ty;
            self.strs[*pos] = s.to_string();
        } else {
            self.anz += 1;
            self.types.insert(*pos, ty);
            self.strs.insert(*pos, s.to_string());
        }
        true
    }

    /// `FinalScanGetCalendar`: 1 for a `[~calendar]` consumed, -1 for an error, 0 otherwise.
    fn final_scan_get_calendar(&mut self, pos: &mut usize, i: &mut usize) -> i32 {
        if self.c0(*i) == '['
            && *i + 1 < self.anz
            && self.types[*i + 1] == SYM_STRING
            && self.c0(*i + 1) == '~'
        {
            *pos += clen(&self.strs[*i]);
            self.types[*i] = SYM_CALDEL;
            *i += 1;
            *pos += clen(&self.strs[*i]);
            let tilde = self.strs[*i].clone();
            self.strs[*i - 1].push_str(&tilde);
            self.types[*i] = SYM_EMPTY;
            self.anz_res -= 1;
            *i += 1;
            if *i >= self.anz {
                return -1;
            }
            *pos += clen(&self.strs[*i]);
            let cal = *i;
            self.types[*i] = SYM_CALENDAR;
            *i += 1;
            while *i < self.anz && self.c0(*i) != ']' {
                *pos += clen(&self.strs[*i]);
                let add = self.strs[*i].clone();
                self.strs[cal].push_str(&add);
                self.types[*i] = SYM_EMPTY;
                self.anz_res -= 1;
                *i += 1;
            }
            if !self.strs[cal].is_empty() && *i < self.anz && self.c0(*i) == ']' {
                self.types[*i] = SYM_CALDEL;
                *pos += clen(&self.strs[*i]);
                *i += 1;
            } else {
                return -1;
            }
            return 1;
        }
        0
    }

    /// `FinalScan`. Rewrites `code` to the normalised format code.
    fn final_scan(&mut self, code: &mut String) -> usize {
        let old_dec_sep = self.dec_sep.clone();
        let mut old_thou_sep = self.thou_sep.clone();
        let old_date_sep = self.date_sep.clone();
        let old_time_sep = self.time_sep.clone();
        let old_time100_sep = self.time100_sep.clone();
        let old_cur_symbol = self.kw.cur_symbol.clone();
        let old_cur_string = self.kw.cur_string.clone();
        let c_old_key_h = first(self.kw.get(NF_KEY_H));
        let c_old_key_mi = first(self.kw.get(NF_KEY_MI));
        let c_old_key_s = first(self.kw.get(NF_KEY_S));
        if equals_char(&old_thou_sep, NBSP) {
            old_thou_sep = " ".to_string();
        }
        let mut pos = 0usize;
        let mut i = 0usize;
        let mut counter: u16 = 0;
        self.anz_res = self.anz;
        self.dec_sep_seen = false;
        let mut thai_t = false;

        match self.scanned_type {
            NUMBERFORMAT_TEXT | NUMBERFORMAT_DEFINED => {
                while i < self.anz {
                    match self.types[i] {
                        SYM_BLANK | SYM_STAR | NF_KEY_GENERAL => {}
                        _ => {
                            if self.types[i] != SYM_DEL || self.c0(i) != '@' {
                                self.types[i] = SYM_STRING;
                            }
                        }
                    }
                    pos += clen(&self.strs[i]);
                    i += 1;
                }
            }
            NUMBERFORMAT_NUMBER
            | NUMBERFORMAT_PERCENT
            | NUMBERFORMAT_CURRENCY
            | NUMBERFORMAT_SCIENTIFIC
            | NUMBERFORMAT_FRACTION => {
                while i < self.anz {
                    if self.scanned_type == NUMBERFORMAT_FRACTION
                        && self.types[i] == SYM_DEL
                        && equals_char(&old_thou_sep, ' ')
                        && equals_char(&self.strs[i], ' ')
                        && !self.frac
                        && self.is_last_blank_before_frac(i)
                    {
                        self.types[i] = SYM_STRING;
                    }
                    let ti = self.types[i];
                    if ti == SYM_BLANK || ti == SYM_STAR || ti == NF_KEY_CCC || ti == NF_KEY_GENERAL
                    {
                        if ti == NF_KEY_GENERAL {
                            self.n_thousand = FLAG_STANDARD_IN_FORMAT;
                        }
                        pos += clen(&self.strs[i]);
                        i += 1;
                    } else if ti == SYM_STRING || ti > 0 {
                        if self.scanned_type == NUMBERFORMAT_SCIENTIFIC && ti == NF_KEY_E {
                            if self.exp {
                                return pos;
                            }
                            self.exp = true;
                            self.exp_pos = i;
                            if self.dec_sep_seen {
                                self.cnt_post = counter;
                            } else {
                                self.cnt_pre = counter;
                            }
                            counter = 0;
                            self.types[i] = SYM_EXP;
                        } else if self.scanned_type == NUMBERFORMAT_FRACTION && self.c0(i) == ' ' {
                            if !self.blank && !self.frac {
                                if self.dec_sep_seen && counter > 0 {
                                    return pos;
                                }
                                self.blank = true;
                                self.blank_pos = i;
                                self.cnt_pre = counter;
                                counter = 0;
                            }
                            self.types[i] = SYM_FRACBLANK;
                        } else if ti == NF_KEY_THAI_T {
                            thai_t = true;
                            self.strs[i] = self.kw.get(ti).to_string();
                        } else {
                            self.types[i] = SYM_STRING;
                        }
                        pos += clen(&self.strs[i]);
                        i += 1;
                    } else if ti == SYM_DEL {
                        let here = self.c0(i);
                        let simplified = if equals_char(&self.thou_sep, here) {
                            ','
                        } else if equals_char(&self.dec_sep, here) {
                            '.'
                        } else {
                            here
                        };
                        match simplified {
                            '#' | '0' | '?' => {
                                if self.n_thousand > 0 {
                                    return pos;
                                } else if self.frac && here == '0' {
                                    return pos;
                                }
                                self.types[i] = SYM_DIGIT;
                                pos += clen(&self.strs[i]);
                                i += 1;
                                counter += 1;
                                while i < self.anz && matches!(self.c0(i), '#' | '0' | '?') {
                                    self.types[i] = SYM_DIGIT;
                                    pos += clen(&self.strs[i]);
                                    counter += 1;
                                    i += 1;
                                }
                            }
                            '-' => {
                                if self.dec_sep_seen
                                    && self.dec_pos + 1 == i as isize
                                    && self.types[self.dec_pos as usize] == SYM_DECSEP
                                {
                                    self.types[i] = SYM_DIGIT;
                                    let head = i;
                                    pos += clen(&self.strs[i]);
                                    i += 1;
                                    counter += 1;
                                    while i < self.anz && self.c0(i) == '-' {
                                        if self.scanned_type == NUMBERFORMAT_CURRENCY
                                            && clen(&self.strs[head]) >= 2
                                            && (i + 1 == self.anz || self.c0(i + 1) != '-')
                                        {
                                            break;
                                        }
                                        let add = self.strs[i].clone();
                                        self.strs[head].push_str(&add);
                                        pos += clen(&add);
                                        self.types[i] = SYM_EMPTY;
                                        self.anz_res -= 1;
                                        counter += 1;
                                        i += 1;
                                    }
                                } else {
                                    self.types[i] = SYM_STRING;
                                    pos += clen(&self.strs[i]);
                                    i += 1;
                                }
                            }
                            '.' | ',' | '\'' | ' ' => {
                                let sep = here;
                                if equals_char(&old_thou_sep, sep) {
                                    let pre = self.previous_char(i);
                                    if self.exp || self.blank || self.frac {
                                        if !equals_char(&old_thou_sep, ' ') {
                                            pos += clen(&self.strs[i]);
                                            self.types[i] = SYM_EMPTY;
                                            self.anz_res -= 1;
                                            i += 1;
                                        } else {
                                            self.types[i] = SYM_STRING;
                                        }
                                    } else if i > 0
                                        && i + 1 < self.anz
                                        && (pre == '#' || pre == '0')
                                        && matches!(self.next_char(i), '#' | '0')
                                    {
                                        pos += clen(&self.strs[i]);
                                        if !self.thousand {
                                            self.thousand = true;
                                        }
                                        self.types[i] = SYM_EMPTY;
                                        self.anz_res -= 1;
                                        i += 1;
                                    } else if i > 0
                                        && (pre == '#' || pre == '0')
                                        && self.previous_type(i) == SYM_DIGIT
                                        && self.n_thousand < FLAG_STANDARD_IN_FORMAT
                                    {
                                        if equals_char(&old_thou_sep, ' ') {
                                            let mut first_sep = true;
                                            let head = i;
                                            let sep_f = self.thou_sep.clone();
                                            while i < self.anz
                                                && self.strs[i] == old_thou_sep
                                                && equals_char(&old_thou_sep, self.next_char(i))
                                            {
                                                pos += clen(&self.strs[i]);
                                                if first_sep {
                                                    first_sep = false;
                                                    self.strs[head] = sep_f.clone();
                                                    self.types[i] = SYM_THSEP;
                                                } else {
                                                    self.strs[head].push_str(&sep_f);
                                                    self.types[i] = SYM_EMPTY;
                                                    self.anz_res -= 1;
                                                }
                                                self.n_thousand += 1;
                                                i += 1;
                                            }
                                            if i + 1 < self.anz && self.strs[i] == old_thou_sep {
                                                pos += clen(&self.strs[i]);
                                                let next_len = clen(self.s(i + 1));
                                                let in_cur = self
                                                    .curr_pos
                                                    .map(|c| pos <= c && c < pos + next_len)
                                                    .unwrap_or(false);
                                                if in_cur
                                                    || self.types[i + 1] == NF_KEY_CCC
                                                    || (i + 2 < self.anz
                                                        && self.c0(i + 1) == '['
                                                        && self.c0(i + 2) == '$')
                                                {
                                                    self.types[i] = SYM_STRING;
                                                } else {
                                                    if first_sep {
                                                        self.strs[head] = sep_f.clone();
                                                        self.types[i] = SYM_THSEP;
                                                    } else {
                                                        self.strs[head].push_str(&sep_f);
                                                        self.types[i] = SYM_EMPTY;
                                                        self.anz_res -= 1;
                                                    }
                                                    self.n_thousand += 1;
                                                }
                                                i += 1;
                                            }
                                        } else {
                                            loop {
                                                self.n_thousand += 1;
                                                self.types[i] = SYM_THSEP;
                                                pos += clen(&self.strs[i]);
                                                self.strs[i] = self.thou_sep.clone();
                                                i += 1;
                                                if !(i < self.anz && self.strs[i] == old_thou_sep) {
                                                    break;
                                                }
                                            }
                                        }
                                    } else {
                                        self.types[i] = SYM_STRING;
                                        let head = i;
                                        pos += clen(&self.strs[i]);
                                        i += 1;
                                        while i < self.anz && self.strs[i] == old_thou_sep {
                                            let add = self.strs[i].clone();
                                            self.strs[head].push_str(&add);
                                            pos += clen(&add);
                                            self.types[i] = SYM_EMPTY;
                                            self.anz_res -= 1;
                                            i += 1;
                                        }
                                    }
                                } else if equals_char(&old_dec_sep, sep) {
                                    if self.blank || self.frac {
                                        return pos;
                                    } else if self.exp {
                                        pos += clen(&self.strs[i]);
                                        self.types[i] = SYM_EMPTY;
                                        self.anz_res -= 1;
                                        i += 1;
                                    } else if self.dec_sep_seen {
                                        self.types[i] = SYM_STRING;
                                        let head = i;
                                        pos += clen(&self.strs[i]);
                                        i += 1;
                                        while i < self.anz && self.strs[i] == old_dec_sep {
                                            let add = self.strs[i].clone();
                                            self.strs[head].push_str(&add);
                                            pos += clen(&add);
                                            self.types[i] = SYM_EMPTY;
                                            self.anz_res -= 1;
                                            i += 1;
                                        }
                                    } else {
                                        pos += clen(&self.strs[i]);
                                        self.types[i] = SYM_DECSEP;
                                        self.strs[i] = self.dec_sep.clone();
                                        self.dec_sep_seen = true;
                                        self.dec_pos = i as isize;
                                        self.cnt_pre = counter;
                                        counter = 0;
                                        i += 1;
                                    }
                                } else if sep == ' '
                                    && self.scanned_type == NUMBERFORMAT_FRACTION
                                    && equals_char(&self.strs[i], ' ')
                                {
                                    if !self.blank && !self.frac {
                                        if self.dec_sep_seen && counter > 0 {
                                            return pos;
                                        }
                                        self.blank = true;
                                        self.blank_pos = i;
                                        self.cnt_pre = counter;
                                        counter = 0;
                                    }
                                    self.types[i] = SYM_STRING;
                                    pos += clen(&self.strs[i]);
                                } else {
                                    self.types[i] = SYM_STRING;
                                    let head = i;
                                    pos += clen(&self.strs[i]);
                                    i += 1;
                                    while i < self.anz && equals_char(&self.strs[i], sep) {
                                        let add = self.strs[i].clone();
                                        self.strs[head].push_str(&add);
                                        pos += clen(&add);
                                        self.types[i] = SYM_EMPTY;
                                        self.anz_res -= 1;
                                        i += 1;
                                    }
                                }
                            }
                            '/' => {
                                if self.scanned_type == NUMBERFORMAT_FRACTION {
                                    if i == 0
                                        || (self.types[i - 1] != SYM_DIGIT
                                            && self.types[i - 1] != SYM_EMPTY)
                                    {
                                        return if pos != 0 { pos } else { 1 };
                                    } else if !self.frac || (self.dec_sep_seen && counter > 0) {
                                        self.frac = true;
                                        self.cnt_post = counter;
                                        counter = 0;
                                        self.types[i] = SYM_FRAC;
                                        pos += clen(&self.strs[i]);
                                        i += 1;
                                    } else {
                                        return pos;
                                    }
                                } else {
                                    self.types[i] = SYM_STRING;
                                    pos += clen(&self.strs[i]);
                                    i += 1;
                                }
                            }
                            '[' => {
                                if self.scanned_type == NUMBERFORMAT_CURRENCY
                                    && i + 1 < self.anz
                                    && self.types[i + 1] == SYM_STRING
                                    && self.c0(i + 1) == '$'
                                {
                                    pos += clen(&self.strs[i]);
                                    self.types[i] = SYM_CURRDEL;
                                    i += 1;
                                    pos += clen(&self.strs[i]);
                                    let dollar = self.strs[i].clone();
                                    self.strs[i - 1].push_str(&dollar);
                                    self.types[i] = SYM_EMPTY;
                                    self.anz_res -= 1;
                                    i += 1;
                                    if i >= self.anz {
                                        return pos;
                                    }
                                    pos += clen(&self.strs[i]);
                                    let r = i;
                                    let mut p = i;
                                    self.types[i] = SYM_CURRENCY;
                                    let mut had_dash = false;
                                    i += 1;
                                    while i < self.anz && self.c0(i) != ']' {
                                        pos += clen(&self.strs[i]);
                                        if had_dash {
                                            let add = self.strs[i].clone();
                                            self.strs[p].push_str(&add);
                                            self.types[i] = SYM_EMPTY;
                                            self.anz_res -= 1;
                                        } else if self.c0(i) == '-' {
                                            had_dash = true;
                                            p = i;
                                            self.types[i] = SYM_CURREXT;
                                        } else {
                                            let add = self.strs[i].clone();
                                            self.strs[p].push_str(&add);
                                            self.types[i] = SYM_EMPTY;
                                            self.anz_res -= 1;
                                        }
                                        i += 1;
                                    }
                                    if !self.strs[r].is_empty() && i < self.anz && self.c0(i) == ']'
                                    {
                                        self.types[i] = SYM_CURRDEL;
                                        pos += clen(&self.strs[i]);
                                        i += 1;
                                    } else {
                                        return pos;
                                    }
                                } else {
                                    self.types[i] = SYM_STRING;
                                    pos += clen(&self.strs[i]);
                                    i += 1;
                                }
                            }
                            _ => {
                                if self.scanned_type == NUMBERFORMAT_PERCENT && here == '%' {
                                    self.types[i] = SYM_PERCENT;
                                } else {
                                    self.types[i] = SYM_STRING;
                                }
                                pos += clen(&self.strs[i]);
                                i += 1;
                            }
                        }
                    } else {
                        // comments are not enabled; unknown symbol types are skipped
                        pos += clen(&self.strs[i]);
                        i += 1;
                    }
                }
                if self.scanned_type == NUMBERFORMAT_FRACTION {
                    if self.frac {
                        self.cnt_exp = counter;
                    } else if self.blank {
                        self.cnt_post = counter;
                    } else {
                        self.cnt_pre = counter;
                    }
                } else if self.exp {
                    self.cnt_exp = counter;
                } else if self.dec_sep_seen {
                    self.cnt_post = counter;
                } else {
                    self.cnt_pre = counter;
                }
                if self.thousand {
                    let max_pos = if self.frac {
                        if self.blank { self.blank_pos } else { 0 }
                    } else if self.dec_sep_seen {
                        self.dec_pos as usize
                    } else if self.exp {
                        self.exp_pos
                    } else {
                        i
                    };
                    let mut count = 0usize;
                    let mut grouping = DigitGroupingIterator::new(self.loc.digit_grouping());
                    let mut first_digit = max_pos;
                    let mut first_grouping = max_pos;
                    let mut j = max_pos;
                    while j > 0 {
                        j -= 1;
                        if self.types[j] == SYM_DIGIT {
                            first_digit = j;
                            count += clen(&self.strs[j]);
                            if j > 0 && count >= grouping.pos() {
                                let sep = self.thou_sep.clone();
                                if !self.insert_symbol(&mut j, SYM_THSEP, &sep) {
                                    return pos;
                                }
                                first_digit = j + 1;
                                first_grouping = j;
                                grouping.advance();
                            }
                        }
                    }
                    if first_grouping < first_digit {
                        self.types[first_grouping] = SYM_EMPTY;
                        self.anz_res -= 1;
                    }
                }
                let mut j = 0;
                while j < self.anz {
                    if self.types[j] == SYM_DIGIT {
                        let head = j;
                        j += 1;
                        while j < self.anz && self.types[j] == SYM_DIGIT {
                            let add = self.strs[j].clone();
                            self.strs[head].push_str(&add);
                            self.types[j] = SYM_EMPTY;
                            self.anz_res -= 1;
                            j += 1;
                        }
                    } else {
                        j += 1;
                    }
                }
            }
            NUMBERFORMAT_DATE => {
                while i < self.anz {
                    match self.types[i] {
                        SYM_BLANK | SYM_STAR | SYM_STRING => {
                            pos += clen(&self.strs[i]);
                            i += 1;
                        }
                        SYM_DEL => {
                            if self.strs[i] == old_date_sep {
                                self.types[i] = SYM_DATESEP;
                                pos += clen(&self.strs[i]);
                                i += 1;
                            } else {
                                let r = self.final_scan_get_calendar(&mut pos, &mut i);
                                if r != 0 {
                                    if r < 0 {
                                        return pos;
                                    }
                                } else {
                                    self.types[i] = SYM_STRING;
                                    pos += clen(&self.strs[i]);
                                    i += 1;
                                }
                            }
                        }
                        NF_KEY_THAI_T | NF_KEY_M | NF_KEY_MM | NF_KEY_MMM | NF_KEY_MMMM
                        | NF_KEY_MMMMM | NF_KEY_Q | NF_KEY_QQ | NF_KEY_D | NF_KEY_DD
                        | NF_KEY_DDD | NF_KEY_DDDD | NF_KEY_YY | NF_KEY_YYYY | NF_KEY_NN
                        | NF_KEY_NNN | NF_KEY_NNNN | NF_KEY_WW | NF_KEY_AAA | NF_KEY_AAAA
                        | NF_KEY_EC | NF_KEY_EEC | NF_KEY_G | NF_KEY_GG | NF_KEY_GGG | NF_KEY_R
                        | NF_KEY_RR => {
                            if self.types[i] == NF_KEY_THAI_T {
                                thai_t = true;
                            }
                            self.strs[i] = self.kw.get(self.types[i]).to_string();
                            pos += clen(&self.strs[i]);
                            i += 1;
                        }
                        _ => {
                            self.types[i] = SYM_STRING;
                            pos += clen(&self.strs[i]);
                            i += 1;
                        }
                    }
                }
            }
            NUMBERFORMAT_TIME => {
                while i < self.anz {
                    match self.types[i] {
                        SYM_BLANK | SYM_STAR | SYM_STRING => {
                            pos += clen(&self.strs[i]);
                            i += 1;
                        }
                        SYM_DEL => match self.c0(i) {
                            '0' => {
                                if self.is_100sec_zero(i, self.dec_sep_seen) {
                                    self.dec_sep_seen = true;
                                    self.types[i] = SYM_DIGIT;
                                    let head = i;
                                    i += 1;
                                    pos += clen(self.s(i));
                                    counter += 1;
                                    while i < self.anz && self.c0(i) == '0' {
                                        let add = self.strs[i].clone();
                                        self.strs[head].push_str(&add);
                                        pos += clen(&add);
                                        self.types[i] = SYM_EMPTY;
                                        self.anz_res -= 1;
                                        counter += 1;
                                        i += 1;
                                    }
                                } else {
                                    return pos;
                                }
                            }
                            '#' | '?' => return pos,
                            '[' => {
                                if self.thousand {
                                    return pos;
                                }
                                self.thousand = true;
                                let c = upper(&self.next_char(i).to_string());
                                let c = first(&c);
                                if c == c_old_key_h {
                                    self.n_thousand = 1;
                                } else if c == c_old_key_mi {
                                    self.n_thousand = 2;
                                } else if c == c_old_key_s {
                                    self.n_thousand = 3;
                                } else {
                                    return pos;
                                }
                                pos += clen(&self.strs[i]);
                                i += 1;
                            }
                            ']' => {
                                if !self.thousand {
                                    return pos;
                                }
                                pos += clen(&self.strs[i]);
                                i += 1;
                            }
                            _ => {
                                pos += clen(&self.strs[i]);
                                if self.strs[i] == old_time_sep {
                                    self.types[i] = SYM_TIMESEP;
                                } else if self.strs[i] == old_time100_sep {
                                    self.dec_sep_seen = true;
                                    self.types[i] = SYM_TIME100SECSEP;
                                } else {
                                    self.types[i] = SYM_STRING;
                                }
                                i += 1;
                            }
                        },
                        NF_KEY_AMPM | NF_KEY_AP => {
                            self.exp = true;
                            self.strs[i] = self.kw.get(self.types[i]).to_string();
                            pos += clen(&self.strs[i]);
                            i += 1;
                        }
                        NF_KEY_THAI_T | NF_KEY_MI | NF_KEY_MMI | NF_KEY_H | NF_KEY_HH
                        | NF_KEY_S | NF_KEY_SS => {
                            if self.types[i] == NF_KEY_THAI_T {
                                thai_t = true;
                            }
                            self.strs[i] = self.kw.get(self.types[i]).to_string();
                            pos += clen(&self.strs[i]);
                            i += 1;
                        }
                        _ => {
                            self.types[i] = SYM_STRING;
                            pos += clen(&self.strs[i]);
                            i += 1;
                        }
                    }
                }
                self.cnt_post = counter;
                if self.exp {
                    self.cnt_exp = 1;
                }
            }
            NUMBERFORMAT_DATETIME => {
                let mut time_part = false;
                while i < self.anz {
                    match self.types[i] {
                        SYM_BLANK | SYM_STAR | SYM_STRING => {
                            pos += clen(&self.strs[i]);
                            i += 1;
                        }
                        SYM_DEL => {
                            let r = self.final_scan_get_calendar(&mut pos, &mut i);
                            if r != 0 {
                                if r < 0 {
                                    return pos;
                                }
                            } else {
                                match self.c0(i) {
                                    '0' => {
                                        if time_part && self.is_100sec_zero(i, self.dec_sep_seen) {
                                            self.dec_sep_seen = true;
                                            self.types[i] = SYM_DIGIT;
                                            let head = i;
                                            i += 1;
                                            pos += clen(self.s(i));
                                            counter += 1;
                                            while i < self.anz && self.c0(i) == '0' {
                                                let add = self.strs[i].clone();
                                                self.strs[head].push_str(&add);
                                                pos += clen(&add);
                                                self.types[i] = SYM_EMPTY;
                                                self.anz_res -= 1;
                                                counter += 1;
                                                i += 1;
                                            }
                                        } else {
                                            return pos;
                                        }
                                    }
                                    '#' | '?' => return pos,
                                    _ => {
                                        pos += clen(&self.strs[i]);
                                        if time_part {
                                            if self.strs[i] == old_time_sep {
                                                self.types[i] = SYM_TIMESEP;
                                            } else if self.strs[i] == old_time100_sep {
                                                self.dec_sep_seen = true;
                                                self.types[i] = SYM_TIME100SECSEP;
                                            } else {
                                                self.types[i] = SYM_STRING;
                                            }
                                        } else if self.strs[i] == old_date_sep {
                                            self.types[i] = SYM_DATESEP;
                                        } else {
                                            self.types[i] = SYM_STRING;
                                        }
                                        i += 1;
                                    }
                                }
                            }
                        }
                        NF_KEY_AMPM | NF_KEY_AP => {
                            time_part = true;
                            self.exp = true;
                            self.strs[i] = self.kw.get(self.types[i]).to_string();
                            pos += clen(&self.strs[i]);
                            i += 1;
                        }
                        NF_KEY_MI | NF_KEY_MMI | NF_KEY_H | NF_KEY_HH | NF_KEY_S | NF_KEY_SS => {
                            time_part = true;
                            self.strs[i] = self.kw.get(self.types[i]).to_string();
                            pos += clen(&self.strs[i]);
                            i += 1;
                        }
                        NF_KEY_M | NF_KEY_MM | NF_KEY_MMM | NF_KEY_MMMM | NF_KEY_MMMMM
                        | NF_KEY_Q | NF_KEY_QQ | NF_KEY_D | NF_KEY_DD | NF_KEY_DDD
                        | NF_KEY_DDDD | NF_KEY_YY | NF_KEY_YYYY | NF_KEY_NN | NF_KEY_NNN
                        | NF_KEY_NNNN | NF_KEY_WW | NF_KEY_AAA | NF_KEY_AAAA | NF_KEY_EC
                        | NF_KEY_EEC | NF_KEY_G | NF_KEY_GG | NF_KEY_GGG | NF_KEY_R
                        | NF_KEY_RR => {
                            time_part = false;
                            self.strs[i] = self.kw.get(self.types[i]).to_string();
                            pos += clen(&self.strs[i]);
                            i += 1;
                        }
                        NF_KEY_THAI_T => {
                            thai_t = true;
                            self.strs[i] = self.kw.get(self.types[i]).to_string();
                            pos += clen(&self.strs[i]);
                            i += 1;
                        }
                        _ => {
                            self.types[i] = SYM_STRING;
                            pos += clen(&self.strs[i]);
                            i += 1;
                        }
                    }
                }
                self.cnt_post = counter;
                if self.exp {
                    self.cnt_exp = 1;
                }
            }
            _ => {}
        }
        if self.scanned_type == NUMBERFORMAT_SCIENTIFIC
            && (self.cnt_pre + self.cnt_post == 0 || self.cnt_exp == 0)
        {
            return pos;
        } else if self.scanned_type == NUMBERFORMAT_FRACTION
            && (self.cnt_exp > 8 || self.cnt_exp == 0)
        {
            return pos;
        }
        if thai_t && self.natnum == 0 {
            self.natnum = 1;
        }

        // concatenate strings, remove quotes for output, and rebuild the format string
        code.clear();
        let old_cur: Vec<char> = old_cur_string.chars().collect();
        let mut i = 0;
        while i < self.anz {
            match self.types[i] {
                SYM_STRING => {
                    let mut string_pos = clen(code);
                    let mut arr_pos = 0usize;
                    let ipos = i;
                    loop {
                        let si = self.strs[i].clone();
                        let sc: Vec<char> = si.chars().collect();
                        if sc.len() == 2 && sc[0] == '\\' {
                            let c = sc[1];
                            match c {
                                '+' | '-' => code.push(c),
                                ' ' | '.' | '/' => {
                                    let st = self.scanned_type;
                                    if (st & NUMBERFORMAT_DATE) == 0
                                        && (equals_char(&self.thou_sep, c)
                                            || equals_char(&self.dec_sep, c)
                                            || (c == ' ' && equals_char(&self.thou_sep, NBSP)))
                                    {
                                        code.push_str(&si);
                                    } else if (st & NUMBERFORMAT_DATE) != 0
                                        && equals_char(&self.date_sep, c)
                                    {
                                        code.push_str(&si);
                                    } else if (st & NUMBERFORMAT_TIME) != 0
                                        && (equals_char(&self.time_sep, c)
                                            || equals_char(&self.time100_sep, c))
                                    {
                                        code.push_str(&si);
                                    } else if (st & NUMBERFORMAT_FRACTION) != 0 {
                                        code.push_str(&si);
                                    } else {
                                        code.push(c);
                                    }
                                }
                                _ => code.push_str(&si),
                            }
                        } else {
                            code.push_str(&si);
                        }
                        if remove_quotes(&mut self.strs[i]) > 0
                            && self.scanned_type == NUMBERFORMAT_CURRENCY
                        {
                            let tmp = upper_chars(
                                &self.strs[ipos].chars().skip(arr_pos).collect::<Vec<char>>(),
                            );
                            if let Some(cpos) = find_from(&tmp, &old_cur, 0) {
                                replace_chars(
                                    &mut self.strs[ipos],
                                    arr_pos + cpos,
                                    old_cur.len(),
                                    &old_cur_symbol,
                                );
                                replace_chars(code, string_pos + cpos, old_cur.len(), &old_cur_symbol);
                            }
                            string_pos = clen(code);
                            arr_pos = if ipos == i {
                                clen(&self.strs[ipos])
                            } else {
                                clen(&self.strs[ipos]) + clen(&self.strs[i])
                            };
                        }
                        if ipos != i {
                            let add = self.strs[i].clone();
                            self.strs[ipos].push_str(&add);
                            self.types[i] = SYM_EMPTY;
                            self.anz_res -= 1;
                        }
                        i += 1;
                        if !(i < self.anz && self.types[i] == SYM_STRING) {
                            break;
                        }
                    }
                    if i < self.anz {
                        i -= 1;
                    }
                    if self.scanned_type == NUMBERFORMAT_CURRENCY && string_pos < clen(code) {
                        let tmp = upper_chars(
                            &self.strs[ipos].chars().skip(arr_pos).collect::<Vec<char>>(),
                        );
                        if let Some(cpos) = find_from(&tmp, &old_cur, 0) {
                            replace_chars(
                                &mut self.strs[ipos],
                                arr_pos + cpos,
                                old_cur.len(),
                                &old_cur_symbol,
                            );
                            replace_chars(code, string_pos + cpos, old_cur.len(), &old_cur_symbol);
                        }
                    }
                }
                SYM_CURRENCY => {
                    code.push_str(&self.strs[i]);
                    remove_quotes(&mut self.strs[i]);
                }
                NF_KEY_THAI_T => {
                    if thai_t && self.natnum == 1 {
                        self.types[i] = SYM_EMPTY;
                        self.anz_res -= 1;
                    } else {
                        code.push_str(&self.strs[i]);
                    }
                }
                SYM_EMPTY => {}
                _ => code.push_str(&self.strs[i]),
            }
            i += 1;
        }
        0
    }

    /// `ScanFormat`: scans one subformat, rewriting `code`. Returns 0 when the code is valid.
    pub fn scan_format(&mut self, code: &mut String) -> usize {
        let chars: Vec<char> = code.chars().collect();
        let mut res = self.symbol_division(&chars);
        if res == 0 {
            res = self.scan_type();
        }
        if res == 0 {
            res = self.final_scan(code);
        }
        res
    }

    /// `CopyInfo`: the scan's non-empty symbols.
    pub fn info(&self) -> FormatInfo {
        let mut strs = Vec::with_capacity(self.anz_res);
        let mut types = Vec::with_capacity(self.anz_res);
        for j in 0..self.anz {
            if strs.len() >= self.anz_res {
                break;
            }
            if self.types[j] != SYM_EMPTY {
                strs.push(self.strs[j].clone());
                types.push(self.types[j]);
            }
        }
        FormatInfo {
            strs,
            types,
            scanned_type: self.scanned_type,
            thousand: self.thousand,
            n_thousand: self.n_thousand,
            cnt_pre: self.cnt_pre,
            cnt_post: self.cnt_post,
            cnt_exp: self.cnt_exp,
        }
    }

    /// `GetAnzResStrings`.
    pub fn res_count(&self) -> usize {
        self.anz_res
    }
}

fn replace_chars(s: &mut String, at: usize, len: usize, with: &str) {
    let chars: Vec<char> = s.chars().collect();
    if at > chars.len() {
        return;
    }
    let end = (at + len).min(chars.len());
    let mut out: String = chars[..at].iter().collect();
    out.push_str(with);
    out.extend(&chars[end..]);
    *s = out;
}

/// `utl::DigitGroupingIterator`.
pub(crate) struct DigitGroupingIterator<'g> {
    groupings: &'g [i32],
    group: usize,
    digits: i32,
    next_pos: i32,
}

impl<'g> DigitGroupingIterator<'g> {
    pub(crate) fn new(groupings: &'g [i32]) -> Self {
        let mut it = DigitGroupingIterator { groupings, group: 0, digits: 3, next_pos: 0 };
        it.set_digits();
        it
    }
    fn is_infinite(&self) -> bool {
        self.group >= self.groupings.len()
    }
    fn grouping(&self) -> i32 {
        self.groupings.get(self.group).map(|&n| n.clamp(0, 0xFFFF)).unwrap_or(0)
    }
    fn set_pos(&mut self) {
        if self.next_pos <= i32::MAX - self.digits {
            self.next_pos += self.digits;
        }
    }
    fn set_digits(&mut self) {
        let prev = self.digits;
        self.digits = self.grouping();
        if self.digits == 0 {
            self.digits = prev;
            self.group = self.groupings.len();
        }
        self.set_pos();
    }
    pub(crate) fn reset(&mut self) {
        self.group = 0;
        self.digits = 3;
        self.next_pos = 0;
        self.set_digits();
    }
    pub(crate) fn get(&self) -> i32 {
        self.digits
    }
    pub(crate) fn pos(&self) -> usize {
        self.next_pos as usize
    }
    pub(crate) fn advance(&mut self) {
        if self.is_infinite() {
            self.set_pos();
        } else {
            self.group += 1;
            self.set_digits();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rso_i18n::localedata::{en_us, locale};

    fn scan(loc: &'static LocaleData, code: &str) -> (usize, String, FormatInfo) {
        let kw = Keywords::new(loc);
        let mut sc = Scanner::new(loc, &kw);
        let mut c = code.to_string();
        let r = sc.scan_format(&mut c);
        (r, c, sc.info())
    }

    #[test]
    fn number_codes() {
        let (r, c, i) = scan(en_us(), "#,##0.00");
        assert_eq!(r, 0);
        assert_eq!(c, "#,##0.00");
        assert_eq!(i.scanned_type, NUMBERFORMAT_NUMBER);
        assert!(i.thousand);
        assert_eq!((i.cnt_pre, i.cnt_post), (4, 2));
        let (r, _, i) = scan(en_us(), "0.00E+00");
        assert_eq!(r, 0);
        assert_eq!(i.scanned_type, NUMBERFORMAT_SCIENTIFIC);
        let (r, _, i) = scan(en_us(), "0%");
        assert_eq!(r, 0);
        assert_eq!(i.scanned_type, NUMBERFORMAT_PERCENT);
        let (r, _, i) = scan(en_us(), "# ?/?");
        assert_eq!(r, 0);
        assert_eq!(i.scanned_type, NUMBERFORMAT_FRACTION);
        let (r, _, i) = scan(en_us(), "0.00_)");
        assert_eq!(r, 0);
        assert_eq!(i.types.last(), Some(&SYM_BLANK));
    }

    #[test]
    fn date_codes() {
        let (r, c, i) = scan(en_us(), "MM/DD/YYYY");
        assert_eq!(r, 0);
        assert_eq!(c, "MM/DD/YYYY");
        assert_eq!(i.scanned_type, NUMBERFORMAT_DATE);
        let (r, _, i) = scan(en_us(), "MM/DD/YYYY HH:MM:SS");
        assert_eq!(r, 0);
        assert_eq!(i.scanned_type, NUMBERFORMAT_DATETIME);
        let (r, _, i) = scan(en_us(), "[HH]:MM");
        assert_eq!(r, 0);
        assert_eq!(i.scanned_type, NUMBERFORMAT_TIME);
        let (r, c, i) = scan(locale("de", "DE"), "TT.MM.JJ");
        assert_eq!(r, 0, "{c}");
        assert_eq!(i.scanned_type, NUMBERFORMAT_DATE);
    }

    #[test]
    fn text_and_currency() {
        let (r, _, i) = scan(en_us(), "@");
        assert_eq!(r, 0);
        assert_eq!(i.scanned_type, NUMBERFORMAT_TEXT);
        let (r, c, i) = scan(en_us(), "[$$-409]#,##0.00");
        assert_eq!(r, 0, "{c}");
        assert_eq!(i.scanned_type, NUMBERFORMAT_CURRENCY);
        let (r, _, i) = scan(en_us(), "General");
        assert_eq!(r, 0);
        assert_eq!(i.scanned_type, NUMBERFORMAT_NUMBER);
        assert_eq!(i.types, vec![NF_KEY_GENERAL]);
        let (r, _, _) = scan(en_us(), "#,##0.00 ?/?");
        assert_ne!(r, 0);
    }
}
