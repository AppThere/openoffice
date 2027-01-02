//! Number formats in Calc documents: ODF data styles (`number:number-style` and its kin) read
//! into format codes as xmloff's `SvXMLNumFormatContext` builds them, and the format each cell
//! shows its value with, as sc's import assigns it through cell styles and `ScXMLImport::SetType`.

use std::collections::HashMap;

use rso_i18n::localedata::{self, LANGUAGE_DONTKNOW, LANGUAGE_SYSTEM};
use rso_i18n::natnum;
use rso_model_core::{Element, Node};
use rso_model_sheet::cell::Cell;
use rso_model_sheet::{CellAddr, CellValue, Sheet, SpreadsheetDocument};
use rso_numfmt::format::{NumberFormat, UNLIMITED_PRECISION};
use rso_numfmt::formatter::{self as fmt, Formatter, LANGUAGE_ENGLISH_US};
use rso_numfmt::keywords::*;
use rso_numfmt::types::*;

/// The data style element kinds (`XML_TOK_STYLES_*_STYLE`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StyleType {
    Number,
    Currency,
    Percentage,
    Date,
    Time,
    Boolean,
    Text,
}

fn style_type(name: &str) -> Option<StyleType> {
    Some(match name {
        "number:number-style" => StyleType::Number,
        "number:currency-style" => StyleType::Currency,
        "number:percentage-style" => StyleType::Percentage,
        "number:date-style" => StyleType::Date,
        "number:time-style" => StyleType::Time,
        "number:boolean-style" => StyleType::Boolean,
        "number:text-style" => StyleType::Text,
        _ => return None,
    })
}

/// `SvXMLDateElementAttributes`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Dea {
    None,
    Any,
    Short,
    Long,
    TextShort,
    TextLong,
}

/// `aDefaultDateFormats`: day of week, day, month, year, hours, minutes, seconds, and whether
/// the style asks for the system format.
const DEFAULT_DATE_FORMATS: &[(u16, [Dea; 7], bool)] = {
    use Dea::*;
    &[
        (
            fmt::NF_DATE_SYSTEM_SHORT,
            [None, Any, Any, Any, None, None, None],
            true,
        ),
        (
            fmt::NF_DATE_SYSTEM_LONG,
            [Any, Any, Any, Any, None, None, None],
            true,
        ),
        (
            fmt::NF_DATE_SYS_MMYY,
            [None, None, Long, Short, None, None, None],
            false,
        ),
        (
            fmt::NF_DATE_SYS_DDMMM,
            [None, Long, TextShort, None, None, None, None],
            false,
        ),
        (
            fmt::NF_DATE_SYS_DDMMYYYY,
            [None, Long, Long, Long, None, None, None],
            false,
        ),
        (
            fmt::NF_DATE_SYS_DDMMYY,
            [None, Long, Long, Short, None, None, None],
            false,
        ),
        (
            fmt::NF_DATE_SYS_DMMMYY,
            [None, Short, TextShort, Short, None, None, None],
            false,
        ),
        (
            fmt::NF_DATE_SYS_DMMMYYYY,
            [None, Short, TextShort, Long, None, None, None],
            false,
        ),
        (
            fmt::NF_DATE_SYS_DMMMMYYYY,
            [None, Short, TextLong, Long, None, None, None],
            false,
        ),
        (
            fmt::NF_DATE_SYS_NNDMMMYY,
            [Short, Short, TextShort, Short, None, None, None],
            false,
        ),
        (
            fmt::NF_DATE_SYS_NNDMMMMYYYY,
            [Short, Short, TextLong, Long, None, None, None],
            false,
        ),
        (
            fmt::NF_DATE_SYS_NNNNDMMMMYYYY,
            [Long, Short, TextLong, Long, None, None, None],
            false,
        ),
        (
            fmt::NF_DATETIME_SYSTEM_SHORT_HHMM,
            [None, Any, Any, Any, Any, Any, None],
            true,
        ),
        (
            fmt::NF_DATETIME_SYS_DDMMYYYY_HHMMSS,
            [None, Any, Any, Any, Any, Any, Any],
            false,
        ),
    ]
};

/// `SvXMLNumFmtDefaults::GetDefaultDateFormat`.
fn default_date_format(e: [Dea; 7], system: bool) -> Option<u16> {
    DEFAULT_DATE_FORMATS.iter().find_map(|(f, d, sys)| {
        let fits = (0..7).all(|i| e[i] == d[i] || (d[i] == Dea::Any && e[i] != Dea::None));
        (*sys == system && fits).then_some(*f)
    })
}

/// `aNumFmtStdColors`: the colors that have a keyword, in keyword order.
const STD_COLORS: [u32; 10] = [
    0x000000, 0x0000FF, 0x00FF00, 0x00FFFF, 0xFF0000, 0xFF00FF, 0x808000, 0x808080, 0xFFFF00, 0xFFFFFF,
];

/// A data style's format: the key AOO would give it, as a format and its language.
#[derive(Clone, Debug)]
pub struct StyleFormat {
    pub format: NumberFormat,
}

/// Which collection of styles a style lives in: the document's automatic styles
/// (`content.xml`) or its common styles (`styles.xml`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Scope {
    Auto,
    Common,
}

/// The number formats of one document.
pub struct CellFormats<'d> {
    formatter: Formatter,
    data: HashMap<(Scope, &'d str), &'d Element>,
    cell_styles: HashMap<(Scope, &'d str), &'d Element>,
    keys: HashMap<(Scope, String), Option<NumberFormat>>,
    /// The document's standard precision: `style:decimal-places` on its default cell style
    /// (the `StandardDecimals` document default), unlimited without it.
    std_prec: u16,
}

/// `StandardDecimals` from the default cell style; `ScDocShell::InitOptions` makes it
/// unlimited when a document has none.
fn standard_precision(styles: &Element) -> u16 {
    styles
        .child("office:styles")
        .into_iter()
        .flat_map(|s| s.elements())
        .filter(|e| e.is("style:default-style") && e.attr("style:family") == Some("table-cell"))
        .flat_map(|e| e.elements())
        .filter(|p| p.is("style:table-cell-properties") || p.is("style:properties"))
        .find_map(|p| p.attr("style:decimal-places"))
        .and_then(|v| v.trim().parse::<i32>().ok())
        .and_then(|v| u16::try_from(v).ok())
        .unwrap_or(UNLIMITED_PRECISION)
}

fn styles_in<'d>(root: &'d Element, container: &str) -> Vec<&'d Element> {
    root.child(container)
        .map(|c| c.elements().collect())
        .unwrap_or_default()
}

/// The text directly inside an element, as SAX `Characters` delivers it to xmloff.
fn chars(e: &Element) -> String {
    e.children
        .iter()
        .filter_map(|n| match n {
            Node::Text(t) => Some(t.as_str()),
            _ => None,
        })
        .collect()
}

fn xml_bool(v: &str) -> Option<bool> {
    match v.trim() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

fn xml_int(v: &str) -> Option<i32> {
    v.trim().parse().ok()
}

/// `MsLangId::convertIsoNamesToLanguage` as the import uses it: unknown becomes the system
/// language.
fn language(lang: Option<&str>, country: Option<&str>) -> u16 {
    let (l, c) = (lang.unwrap_or(""), country.unwrap_or(""));
    if l.is_empty() && c.is_empty() {
        return LANGUAGE_SYSTEM;
    }
    match localedata::language_id(l, c) {
        LANGUAGE_DONTKNOW => LANGUAGE_SYSTEM,
        id => id,
    }
}

/// The language the formatter works in for a `LanguageType`: the system language is en-US.
fn effective(lang: u16) -> u16 {
    if lang == LANGUAGE_SYSTEM || lang == LANGUAGE_DONTKNOW {
        LANGUAGE_ENGLISH_US
    } else {
        lang
    }
}

/// `SvXMLNumberInfo`.
#[derive(Default)]
struct NumberInfo {
    decimals: i32,
    integer: i32,
    exp_digits: i32,
    numer_digits: i32,
    denom_digits: i32,
    grouping: bool,
    dec_replace: bool,
    var_decimals: bool,
    display_factor: f64,
    /// Sorted by position.
    embedded: Vec<(i32, String)>,
}

impl NumberInfo {
    fn read(e: &Element) -> NumberInfo {
        let mut n = NumberInfo {
            decimals: -1,
            integer: -1,
            exp_digits: -1,
            numer_digits: -1,
            denom_digits: -1,
            display_factor: 1.0,
            ..Default::default()
        };
        for (k, v) in &e.attrs {
            match k.as_str() {
                "number:decimal-places" => n.decimals = xml_int(v).unwrap_or(n.decimals),
                "number:min-integer-digits" => n.integer = xml_int(v).unwrap_or(n.integer),
                "number:grouping" => n.grouping = xml_bool(v).unwrap_or(n.grouping),
                "number:display-factor" => n.display_factor = v.trim().parse().unwrap_or(n.display_factor),
                "number:decimal-replacement" => {
                    if v.is_empty() {
                        n.var_decimals = true;
                    } else {
                        n.dec_replace = true;
                    }
                }
                "number:min-exponent-digits" => n.exp_digits = xml_int(v).unwrap_or(n.exp_digits),
                "number:min-numerator-digits" => n.numer_digits = xml_int(v).unwrap_or(n.numer_digits),
                "number:min-denominator-digits" => n.denom_digits = xml_int(v).unwrap_or(n.denom_digits),
                _ => {}
            }
        }
        if e.is("number:number") {
            for t in e.elements().filter(|c| c.is("number:embedded-text")) {
                let pos = t.attr("number:position").and_then(xml_int).unwrap_or(0);
                let text = chars(t);
                if text.is_empty() {
                    continue;
                }
                match n.embedded.binary_search_by_key(&pos, |(p, _)| *p) {
                    Ok(i) => n.embedded[i].1.push_str(&text),
                    Err(i) => n.embedded.insert(i, (pos, text)),
                }
            }
        }
        n
    }
}

/// `SvXMLNumFormatContext`: builds one data style's format code.
struct Builder<'f> {
    f: &'f mut Formatter,
    typ: StyleType,
    lang: u16,
    code: String,
    calendar: String,
    truncate: bool,
    auto_dec: bool,
    auto_int: bool,
    has_extra_text: bool,
    has_long_dow: bool,
    has_era: bool,
    has_date_time: bool,
    date: [Dea; 7],
    date_no_default: bool,
}

impl Builder<'_> {
    fn loc(&self) -> &'static localedata::LocaleData {
        localedata::locale_for_id(effective(self.lang))
    }

    fn keyword(&mut self, key: i16) -> String {
        self.f.keyword(effective(self.lang), key)
    }

    /// `AddToCode`.
    fn add_to_code(&mut self, s: &str) {
        self.code.push_str(s);
        self.has_extra_text = true;
    }

    /// `lcl_ValidChar`.
    fn valid_char(&self, c: char) -> bool {
        use StyleType::*;
        let numeric = matches!(self.typ, Number | Currency | Percentage);
        let ts = self.loc().thousand_sep.chars().next().unwrap_or('\0');
        if numeric && (c == ts || (c == ' ' && ts == '\u{A0}')) {
            return false;
        }
        if matches!(c, ' ' | '-' | '/' | '.' | ',' | ':' | '\'') {
            return true;
        }
        if self.typ == Percentage && c == '%' {
            return true;
        }
        numeric && (c == '(' || c == ')')
    }

    /// `lcl_EnquoteIfNecessary`.
    fn enquote(&self, content: &str) -> String {
        let mut v: Vec<char> = content.chars().collect();
        let n = v.len();
        let mut quote = true;
        if (n == 1 && self.valid_char(v[0])) || (n == 2 && self.valid_char(v[0]) && v[1] == ' ') {
            quote = false;
        } else if self.typ == StyleType::Percentage
            && n > 1
            && let Some(pos) = v.iter().position(|&c| c == '%')
        {
            if pos + 1 < n && !(pos + 2 == n && self.valid_char(v[pos + 1])) {
                v.insert(pos + 1, '"');
                v.push('"');
            }
            if pos > 0 && !(pos == 1 && self.valid_char(v[0])) {
                v.insert(pos, '"');
                v.insert(0, '"');
            }
            quote = false;
        }
        if quote {
            let escape = v.contains(&'"');
            let mut out: Vec<char> = Vec::new();
            out.push('"');
            for c in &v {
                if *c == '"' {
                    out.extend(['"', '\\', '"']);
                }
                out.push(*c);
            }
            out.push('"');
            if escape {
                if out.len() > 2 && out[0] == '"' && out[1] == '"' {
                    out.drain(..2);
                }
                let l = out.len();
                if l > 2 && out[l - 1] == '"' && out[l - 2] == '"' {
                    out.truncate(l - 2);
                }
            }
            v = out;
        }
        v.into_iter().collect()
    }

    /// `UpdateCalendar`.
    fn update_calendar(&mut self, cal: &str) {
        if cal != self.calendar {
            self.calendar = cal.to_string();
            if !cal.is_empty() {
                self.code.push_str("[~");
                self.code.push_str(cal);
                self.code.push(']');
            }
        }
    }

    /// `AddNfKeyword`.
    fn add_keyword(&mut self, mut key: i16) {
        if matches!(key, NF_KEY_G | NF_KEY_GG | NF_KEY_GGG) {
            self.has_era = true;
        }
        if key == NF_KEY_NNNN {
            key = NF_KEY_NNN;
            self.has_long_dow = true;
        }
        let mut word = self.keyword(key);
        if matches!(
            key,
            NF_KEY_H | NF_KEY_HH | NF_KEY_MI | NF_KEY_MMI | NF_KEY_S | NF_KEY_SS
        ) {
            if !self.truncate && !self.has_date_time {
                word = format!("[{word}]");
            }
            self.has_date_time = true;
        }
        self.code.push_str(&word);
        let d = &mut self.date;
        match key {
            NF_KEY_NN => d[0] = Dea::Short,
            NF_KEY_NNN | NF_KEY_NNNN => d[0] = Dea::Long,
            NF_KEY_D => d[1] = Dea::Short,
            NF_KEY_DD => d[1] = Dea::Long,
            NF_KEY_M => d[2] = Dea::Short,
            NF_KEY_MM => d[2] = Dea::Long,
            NF_KEY_MMM => d[2] = Dea::TextShort,
            NF_KEY_MMMM => d[2] = Dea::TextLong,
            NF_KEY_YY => d[3] = Dea::Short,
            NF_KEY_YYYY => d[3] = Dea::Long,
            NF_KEY_H => d[4] = Dea::Short,
            NF_KEY_HH => d[4] = Dea::Long,
            NF_KEY_MI => d[5] = Dea::Short,
            NF_KEY_MMI => d[5] = Dea::Long,
            NF_KEY_S => d[6] = Dea::Short,
            NF_KEY_SS => d[6] = Dea::Long,
            NF_KEY_AP | NF_KEY_AMPM => {}
            _ => self.date_no_default = true,
        }
    }

    /// `ReplaceNfKeyword`: swaps a keyword at the end of the code for another.
    fn replace_keyword(&mut self, old: i16, new: i16) -> bool {
        let o = self.keyword(old);
        if self.code.ends_with(&o) {
            self.code.truncate(self.code.len() - o.len());
            let n = self.keyword(new);
            self.code.push_str(&n);
            true
        } else {
            false
        }
    }

    /// `AddNumber`.
    fn add_number(&mut self, info: &NumberInfo) {
        self.auto_dec = info.decimals < 0;
        self.auto_int = info.integer < 0;
        let lang = effective(self.lang);
        let mut prec = info.decimals.max(0) as u16;
        let leading = info.integer.max(0) as u16;
        if self.auto_dec {
            if self.typ == StyleType::Currency {
                prec = self.loc().default_currency().map_or(2, |c| c.digits);
            } else {
                let g = self.f.standard_name(lang);
                self.code.push_str(&g);
                return;
            }
        }
        let gen_prec = if info.dec_replace || info.var_decimals {
            0
        } else {
            prec
        };
        let grouping = info.grouping && info.embedded.is_empty();
        let mut num: Vec<char> = self
            .f
            .generate_number_code(lang, grouping, gen_prec, leading)
            .chars()
            .collect();
        if info.exp_digits >= 0 && leading == 0 && !grouping && info.embedded.is_empty() {
            while num.first() == Some(&'#') {
                num.remove(0);
            }
        }
        if let Some((last_pos, _)) = info.embedded.last() {
            let sep: Vec<char> = self.loc().decimal_sep.chars().collect();
            let mut zero = find(&num, &sep).unwrap_or(num.len()) as i32;
            if *last_pos >= zero {
                let add = (*last_pos + 1 - zero) as usize;
                for _ in 0..add {
                    num.insert(0, '#');
                }
                zero += add as i32;
            }
            for (pos, text) in &info.embedded {
                let at = zero - pos;
                if *pos >= 0 && at >= 0 {
                    let quoted: Vec<char> = format!("\"{text}\"").chars().collect();
                    let at = (at as usize).min(num.len());
                    num.splice(at..at, quoted);
                }
            }
        }
        self.code.extend(num);
        if (info.dec_replace || info.var_decimals) && prec > 0 {
            let c = if info.dec_replace { '-' } else { '#' };
            self.code.push_str(self.loc().decimal_sep);
            self.code.extend(std::iter::repeat_n(c, usize::from(prec)));
        }
        if info.display_factor != 1.0 && info.display_factor > 0.0 {
            let seps = rso_base::math::round(
                info.display_factor.log10() / 3.0,
                0,
                rso_base::math::RoundingMode::Corrected,
            ) as i32;
            for _ in 0..seps.max(0) {
                self.code.push_str(self.loc().thousand_sep);
            }
        }
    }

    /// `AddCurrency`.
    fn add_currency(&mut self, content: &str, lang: u16) {
        let mut automatic = false;
        let mut symbol = content.to_string();
        if symbol.is_empty() {
            symbol = self
                .loc()
                .compatibility_currency()
                .map(|c| c.symbol.to_string())
                .unwrap_or_default();
            automatic = true;
        } else if lang == LANGUAGE_SYSTEM && symbol == "CCC" {
            automatic = true;
        }
        if automatic {
            let c: Vec<char> = self.code.chars().collect();
            let n = c.len();
            if n > 1 && c[n - 1] == '"' {
                let mut first = n as i64 - 2;
                while first >= 0 && c[first as usize] != '"' {
                    first -= 1;
                }
                if first >= 0 {
                    let first = first as usize;
                    let mut s: String = c[..first].iter().collect();
                    if n > first + 2 {
                        s.extend(&c[first + 1..n - 1]);
                    }
                    self.code = s;
                }
            }
        }
        if !automatic {
            self.code.push_str("[$");
        }
        self.code.push_str(&symbol);
        if !automatic {
            if lang != LANGUAGE_SYSTEM {
                self.code.push_str(&format!("-{lang:X}"));
            }
            self.code.push(']');
        }
    }

    /// `AddColor`.
    fn add_color(&mut self, color: u32) {
        if let Some(i) = STD_COLORS.iter().position(|&c| c == color) {
            let name = self.keyword(NF_KEY_FIRSTCOLOR + i as i16);
            self.code.insert_str(0, &format!("[{name}]"));
        }
    }

    /// `SvXMLNumFmtElementContext::EndElement` for one child of the data style.
    fn element(&mut self, e: &Element) {
        let attr = |n: &str| e.attr(n);
        let long = attr("number:style").map(str::trim) == Some("long");
        let textual = attr("number:textual").and_then(xml_bool).unwrap_or(false);
        let cal = attr("number:calendar").unwrap_or("").to_string();
        let info = NumberInfo::read(e);
        match e.name.as_str() {
            "number:text" => {
                let mut content = chars(e);
                if self.has_long_dow && self.loc().long_date_day_of_week_sep == content {
                    if self.replace_keyword(NF_KEY_NNN, NF_KEY_NNNN) {
                        content.clear();
                    }
                    self.has_long_dow = false;
                }
                if !content.is_empty() {
                    let q = self.enquote(&content);
                    self.add_to_code(&q);
                }
            }
            "number:number" => self.add_number(&info),
            "number:currency-symbol" => {
                let l = language(attr("number:language"), attr("number:country"));
                self.add_currency(&chars(e), l);
            }
            "number:text-content" => self.add_to_code("@"),
            "number:boolean" => {}
            "number:day" => {
                self.update_calendar(&cal);
                self.add_keyword(if long { NF_KEY_DD } else { NF_KEY_D });
            }
            "number:month" => {
                self.update_calendar(&cal);
                self.add_keyword(match (textual, long) {
                    (true, true) => NF_KEY_MMMM,
                    (true, false) => NF_KEY_MMM,
                    (false, true) => NF_KEY_MM,
                    (false, false) => NF_KEY_M,
                });
            }
            "number:year" => {
                self.update_calendar(&cal);
                let k = match (self.has_era, long) {
                    (true, true) => NF_KEY_EEC,
                    (true, false) => NF_KEY_EC,
                    (false, true) => NF_KEY_YYYY,
                    (false, false) => NF_KEY_YY,
                };
                self.add_keyword(k);
            }
            "number:era" => {
                self.update_calendar(&cal);
                self.add_keyword(if long { NF_KEY_GGG } else { NF_KEY_G });
            }
            "number:day-of-week" => {
                self.update_calendar(&cal);
                self.add_keyword(if long { NF_KEY_NNNN } else { NF_KEY_NN });
            }
            "number:week-of-year" => {
                self.update_calendar(&cal);
                self.add_keyword(NF_KEY_WW);
            }
            "number:quarter" => {
                self.update_calendar(&cal);
                self.add_keyword(if long { NF_KEY_QQ } else { NF_KEY_Q });
            }
            "number:hours" => self.add_keyword(if long { NF_KEY_HH } else { NF_KEY_H }),
            "number:am-pm" => self.add_keyword(NF_KEY_AMPM),
            "number:minutes" => self.add_keyword(if long { NF_KEY_MMI } else { NF_KEY_MI }),
            "number:seconds" => {
                self.add_keyword(if long { NF_KEY_SS } else { NF_KEY_S });
                if info.decimals > 0 {
                    let sep = self.loc().decimal_sep;
                    for c in sep.chars() {
                        self.add_to_code(&c.to_string());
                    }
                    for _ in 0..info.decimals {
                        self.add_to_code("0");
                    }
                }
            }
            "number:fraction" => {
                let mut info = info;
                if info.integer >= 0 {
                    info.decimals = 0;
                    self.add_number(&info);
                    self.add_to_code(" ");
                }
                for _ in 0..info.numer_digits.max(0) {
                    self.add_to_code("?");
                }
                self.add_to_code("/");
                for _ in 0..info.denom_digits.max(0) {
                    self.add_to_code("?");
                }
            }
            "number:scientific-number" => {
                self.add_number(&info);
                self.add_to_code("E+");
                for _ in 0..info.exp_digits.max(0) {
                    self.add_to_code("0");
                }
            }
            "style:text-properties" | "style:properties" => {
                if let Some(c) = attr("fo:color").and_then(parse_color) {
                    self.add_color(c);
                }
            }
            _ => {}
        }
    }
}

fn find(hay: &[char], needle: &[char]) -> Option<usize> {
    if needle.is_empty() || needle.len() > hay.len() {
        return None;
    }
    (0..=hay.len() - needle.len()).find(|&i| hay[i..i + needle.len()] == *needle)
}

fn parse_color(v: &str) -> Option<u32> {
    let v = v.trim().strip_prefix('#')?;
    if v.len() != 6 {
        return None;
    }
    u32::from_str_radix(v, 16).ok()
}

impl<'d> CellFormats<'d> {
    /// Collects the styles of a document.
    pub fn new(doc: &'d SpreadsheetDocument) -> Self {
        let mut data = HashMap::new();
        let mut cell_styles = HashMap::new();
        let mut add = |scope: Scope, list: Vec<&'d Element>| {
            for e in list {
                let Some(name) = e.attr("style:name") else {
                    continue;
                };
                if style_type(&e.name).is_some() {
                    data.insert((scope, name), e);
                } else if e.is("style:style") && e.attr("style:family") == Some("table-cell") {
                    cell_styles.insert((scope, name), e);
                }
            }
        };
        add(
            Scope::Auto,
            styles_in(&doc.content.root, "office:automatic-styles"),
        );
        add(Scope::Common, styles_in(&doc.styles.root, "office:styles"));
        CellFormats {
            formatter: Formatter::new(),
            data,
            cell_styles,
            keys: HashMap::new(),
            std_prec: standard_precision(&doc.styles.root),
        }
    }

    /// The format of a data style, looked up in `scope` and then in the common styles
    /// (`XMLTableStyleContext::GetNumberFormat`).
    fn data_style(&mut self, scope: Scope, name: &str) -> Option<NumberFormat> {
        let scope = if self.data.contains_key(&(scope, name)) {
            scope
        } else {
            Scope::Common
        };
        let key = (scope, name.to_string());
        if let Some(k) = self.keys.get(&key) {
            return k.clone();
        }
        let &e = self.data.get(&(scope, name))?;
        // Guards against a style whose conditions refer back to it.
        self.keys.insert(key.clone(), None);
        let f = self.create(scope, e);
        self.keys.insert(key, Some(f.clone()));
        Some(f)
    }

    /// `SvXMLNumFormatContext` and `CreateAndInsert`.
    fn create(&mut self, scope: Scope, e: &'d Element) -> NumberFormat {
        let typ = style_type(&e.name).unwrap_or(StyleType::Number);
        let a = |n: &str| e.attr(n);
        let lang = language(a("number:language"), a("number:country"));
        let auto_order = a("number:automatic-order").and_then(xml_bool).unwrap_or(false);
        let from_system = a("number:format-source").map(str::trim) == Some("language");
        let truncate = a("number:truncate-on-overflow")
            .and_then(xml_bool)
            .unwrap_or(true);
        let mut code = String::new();
        if let Some(format) = a("number:transliteration-format").filter(|f| !f.is_empty()) {
            let nat = natnum::natnum_from_xml(format, a("number:transliteration-style").unwrap_or(""));
            code.push_str(&format!("[NatNum{nat}"));
            let tl = localedata::language_id(
                a("number:transliteration-language").unwrap_or(""),
                a("number:transliteration-country").unwrap_or(""),
            );
            let tl = if tl == LANGUAGE_DONTKNOW {
                LANGUAGE_SYSTEM
            } else {
                tl
            };
            if tl != lang && tl != LANGUAGE_SYSTEM {
                code.push_str(&format!("][$-{tl:X}"));
            }
            code.push(']');
        }
        let mut b = Builder {
            f: &mut self.formatter,
            typ,
            lang,
            code,
            calendar: String::new(),
            truncate,
            auto_dec: false,
            auto_int: false,
            has_extra_text: false,
            has_long_dow: false,
            has_era: false,
            has_date_time: false,
            date: [Dea::None; 7],
            date_no_default: false,
        };
        let mut conditions: Vec<(&str, &str)> = Vec::new();
        for c in e.elements() {
            if c.is("style:map") {
                conditions.push((
                    c.attr("style:condition").unwrap_or(""),
                    c.attr("style:apply-style-name").unwrap_or(""),
                ));
            } else {
                b.element(c);
            }
        }
        let Builder {
            mut code,
            auto_dec,
            auto_int,
            has_extra_text,
            date,
            date_no_default,
            ..
        } = b;
        let flang = effective(lang);

        // The conditions, with the codes of the styles they apply.
        let mut cond = String::new();
        for (i, (condition, apply)) in conditions.iter().enumerate() {
            let Some(applied) = self.data_style(scope, apply) else {
                continue;
            };
            let Some(real) = condition.strip_prefix("value()") else {
                continue;
            };
            let first = cond.is_empty();
            let mut default = first && conditions.len() == 1 && real == ">=0";
            if typ == StyleType::Text && i == 2 {
                default = true;
            }
            if !default {
                let mut real = real.to_string();
                let dec = localedata::locale_for_id(flang).decimal_sep;
                if let Some(p) = real.find('.')
                    && dec != "."
                {
                    real.replace_range(p..p + 1, dec);
                }
                cond.push('[');
                cond.push_str(&real);
                cond.push(']');
            }
            cond.push_str(applied.code());
            cond.push(';');
        }
        if code.is_empty() {
            code.push_str("\"\"");
        }
        code.insert_str(0, &cond);

        let f = &mut self.formatter;
        let mut found: Option<NumberFormat> = None;
        let plain =
            typ == StyleType::Number && !has_extra_text && conditions.is_empty() && !code.starts_with('[');
        if auto_dec && plain {
            found = Some(f.general(flang));
        }
        if auto_int && plain {
            found = f.builtin(flang, fmt::NF_NUMBER_SYSTEM);
        }
        if typ == StyleType::Boolean {
            found = f.builtin(flang, fmt::NF_BOOLEAN);
        }
        if typ == StyleType::Date
            && auto_order
            && !date_no_default
            && let Some(o) = default_date_format(date, from_system)
        {
            found = f.builtin(flang, o);
        }
        if found.is_none() && !code.is_empty() {
            found = f.format(&code, flang).ok();
        }
        if let Some(cur) = &found
            && !auto_order
        {
            let swap = match f.offset_of_code(flang, cur.code()) {
                Some(fmt::NF_DATE_SYS_DMMMYYYY) => Some(fmt::NF_DATE_DIN_DMMMYYYY),
                Some(fmt::NF_DATE_SYS_DMMMMYYYY) => Some(fmt::NF_DATE_DIN_DMMMMYYYY),
                _ => None,
            };
            if let Some(n) = swap.and_then(|o| f.builtin(flang, o))
                && n.code() == cur.code()
            {
                found = Some(n);
            }
        }
        found.unwrap_or_else(|| f.general(flang))
    }

    /// The format a cell style gives its cells, following parent styles to `Default`.
    fn cell_style_format(&mut self, scope: Scope, name: &str, depth: u32) -> Option<NumberFormat> {
        let (scope, e) = match self.cell_styles.get(&(scope, name)) {
            Some(e) => (scope, *e),
            None => (Scope::Common, *self.cell_styles.get(&(Scope::Common, name))?),
        };
        if let Some(ds) = e.attr("style:data-style-name").filter(|s| !s.is_empty())
            && let Some(f) = self.data_style(scope, ds)
        {
            return Some(f);
        }
        if depth > 20 {
            return None;
        }
        match e.attr("style:parent-style-name").filter(|s| !s.is_empty()) {
            Some(p) => self.cell_style_format(Scope::Common, p, depth + 1),
            None if name != "Default" => self.cell_style_format(Scope::Common, "Default", depth + 1),
            None => None,
        }
    }

    /// The format a cell shows its value with: its style's, or the one `ScXMLImport::SetType`
    /// puts in its place when the style's format doesn't fit the value's type.
    pub fn format(&mut self, sheet: &Sheet, addr: CellAddr, cell: &Cell) -> NumberFormat {
        let style = cell
            .attr("table:style-name")
            .filter(|s| !s.is_empty())
            .or_else(|| {
                sheet
                    .row(addr.row)
                    .and_then(|r| r.default_cell_style())
                    .filter(|s| !s.is_empty())
            })
            .or_else(|| {
                sheet
                    .column(addr.col)
                    .and_then(|c| c.default_cell_style())
                    .filter(|s| !s.is_empty())
            });
        let styled = style.and_then(|s| self.cell_style_format(Scope::Auto, s, 0));
        let current = styled
            .clone()
            .or_else(|| self.cell_style_format(Scope::Common, "Default", 0))
            .unwrap_or_else(|| self.formatter.general(LANGUAGE_ENGLISH_US));
        // A cell without any style keeps its format (`SetStyleToRanges` skips it).
        if style.is_none() {
            return current;
        }
        let cell_type = match cell.attr("office:value-type") {
            Some("float") => NUMBERFORMAT_NUMBER,
            Some("time") => NUMBERFORMAT_TIME,
            Some("date") => NUMBERFORMAT_DATETIME,
            Some("percentage") => NUMBERFORMAT_PERCENT,
            Some("currency") => NUMBERFORMAT_CURRENCY,
            Some("boolean") => NUMBERFORMAT_LOGICAL,
            _ => return current,
        };
        set_type(&mut self.formatter, current, cell_type)
    }

    /// What a cell shows (`ScCellFormat::GetString`): a value through its number format, a
    /// one-line string through the format's text section if it has one, and anything else
    /// (text with several lines, an empty cell) as it is.
    pub fn display_text(&mut self, sheet: &Sheet, addr: CellAddr, cell: &Cell) -> String {
        let v = match cell.value() {
            CellValue::Empty => return cell.text(),
            CellValue::Text(_) => {
                let text = cell.text();
                if text.contains('\n') {
                    // An edit cell: AOO shows its paragraphs without the format.
                    return text;
                }
                let f = self.format(sheet, addr, cell);
                return f.output_text(&text).map_or(text, |o| o.text);
            }
            v => match v.number() {
                Some(n) => n,
                None => return cell.text(),
            },
        };
        let f = self.format(sheet, addr, cell);
        f.output_prec(v, self.std_prec).text
    }

    /// Whether a cell's format is a text format (`SvNumberFormatter::IsTextFormat`).
    pub fn is_text_format(&mut self, sheet: &Sheet, addr: CellAddr, cell: &Cell) -> bool {
        self.format(sheet, addr, cell).format_type() & NUMBERFORMAT_TEXT != 0
    }
}

/// `ScXMLImport::SetType`: the locale's standard format of the cell's type when the current
/// format is of another type.
fn set_type(f: &mut Formatter, current: NumberFormat, cell_type: i16) -> NumberFormat {
    let cur = current.format_type() & !NUMBERFORMAT_DEFINED;
    let number_ok = cell_type == NUMBERFORMAT_NUMBER
        && matches!(
            cur,
            NUMBERFORMAT_SCIENTIFIC | NUMBERFORMAT_FRACTION | NUMBERFORMAT_LOGICAL | 0
        );
    let date_ok = cell_type == NUMBERFORMAT_DATETIME && cur == NUMBERFORMAT_DATE;
    if cell_type != cur && !(number_ok || cur == NUMBERFORMAT_TEXT) && !date_ok {
        return f.standard_format(cell_type, current.language());
    }
    current
}
