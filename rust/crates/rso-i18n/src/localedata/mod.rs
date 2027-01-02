//! Locale data: separators, keywords, currencies, built-in format codes and calendar names.
//!
//! The tables are generated from AOO's `main/i18npool/source/localedata/data/*.xml` by
//! `gen/localedata.py`; this module holds the types and the lookups that AOO's
//! `LocaleDataWrapper` and `MsLangId` provide.

#[rustfmt::skip]
mod generated;

/// A currency of a locale (`<Currency>`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Currency {
    /// ISO 4217 code, `CurrencyID`.
    pub id: &'static str,
    /// `CurrencySymbol`, such as `$`.
    pub symbol: &'static str,
    /// `BankSymbol`, such as `USD`.
    pub bank_symbol: &'static str,
    /// `CurrencyName`.
    pub name: &'static str,
    /// `DecimalPlaces`.
    pub digits: u16,
    /// The locale's default currency.
    pub default: bool,
    /// `usedInCompatibleFormatCodes`: the currency that old format codes without a `[$…]`
    /// bracket mean.
    pub compatible: bool,
    /// Only kept to read old documents.
    pub legacy_only: bool,
}

/// What a built-in format code is for (`<FormatElement msgtype=…>`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormatUsage {
    FixedNumber,
    FractionNumber,
    PercentNumber,
    ScientificNumber,
    Currency,
    Date,
    Time,
    DateTime,
}

/// One built-in format code of a locale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatElement {
    /// `formatindex`, the `NfIndexTableOffset` the code fills.
    pub index: u16,
    pub usage: FormatUsage,
    pub default: bool,
    /// `type`: `short`, `medium` or `long`.
    pub kind: &'static str,
    pub code: &'static str,
}

/// A day, month or era name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Name {
    pub id: &'static str,
    pub abbrev: &'static str,
    pub full: &'static str,
}

/// One of the locale's calendars (`LC_CALENDAR`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Calendar {
    /// `unoid`: `gregorian`, `gengou`, `ROC`, `buddhist`, `hanja`, `hijri` or `jewish`.
    pub id: &'static str,
    pub default: bool,
    pub days: &'static [Name],
    pub months: &'static [Name],
    pub eras: &'static [Name],
    pub start_day_of_week: &'static str,
    pub minimal_days_in_first_week: u16,
}

/// The data of one locale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocaleData {
    /// BCP 47 tag, such as `en-US`.
    pub tag: &'static str,
    pub lang: &'static str,
    pub country: &'static str,
    /// The `LanguageType` AOO uses for the locale.
    pub lang_id: u16,
    pub date_sep: &'static str,
    pub thousand_sep: &'static str,
    pub decimal_sep: &'static str,
    pub time_sep: &'static str,
    pub time100sec_sep: &'static str,
    pub list_sep: &'static str,
    pub am: &'static str,
    pub pm: &'static str,
    pub true_word: &'static str,
    pub false_word: &'static str,
    pub long_date_day_of_week_sep: &'static str,
    pub long_date_day_sep: &'static str,
    pub long_date_month_sep: &'static str,
    pub long_date_year_sep: &'static str,
    pub quarters: [&'static str; 4],
    pub quarter_abbrevs: [&'static str; 4],
    pub currencies: &'static [Currency],
    pub formats: &'static [FormatElement],
    /// The calendars in locale data order; the default one is usually Gregorian.
    pub calendars: &'static [Calendar],
}

/// `LANGUAGE_DONTKNOW`.
pub const LANGUAGE_DONTKNOW: u16 = 0x03FF;
/// `LANGUAGE_SYSTEM`.
pub const LANGUAGE_SYSTEM: u16 = 0x0000;
/// `LANGUAGE_ENGLISH_US`.
pub const LANGUAGE_ENGLISH_US: u16 = 0x0409;

impl LocaleData {
    /// The default calendar.
    pub fn calendar(&self) -> &'static Calendar {
        self.calendars
            .iter()
            .find(|c| c.default)
            .unwrap_or(&self.calendars[0])
    }

    /// The calendar with the given `unoid`.
    pub fn calendar_by_id(&self, id: &str) -> Option<&'static Calendar> {
        self.calendars.iter().find(|c| c.id == id)
    }

    /// The locale's default currency, or its first.
    pub fn default_currency(&self) -> Option<&'static Currency> {
        self.currencies
            .iter()
            .find(|c| c.default)
            .or_else(|| self.currencies.first())
    }

    /// The currency that format codes without a `[$…]` bracket mean
    /// (`LocaleDataWrapper::getCurrSymbol` in compatibility mode, `GetCompatibilityCurrency`).
    pub fn compatibility_currency(&self) -> Option<&'static Currency> {
        self.currencies
            .iter()
            .find(|c| c.compatible)
            .or_else(|| self.default_currency())
    }

    /// `LocaleDataWrapper::getCurrPositiveFormat` and `getCurrNegativeFormat`: where the
    /// currency symbol, the sign and a blank go, read from the locale's currency format codes
    /// (`getCurrFormatsImpl`). The numbers are those of `NfCurrencyEntry`'s
    /// `CompletePositiveFormatString` (0 to 3) and `CompleteNegativeFormatString` (0 to 15).
    pub fn curr_formats(&self) -> (u16, u16) {
        let codes: Vec<&FormatElement> = self
            .formats
            .iter()
            .filter(|f| f.usage == FormatUsage::Currency)
            .collect();
        if codes.is_empty() {
            return (0, 0);
        }
        // A negative code and a default, medium preferred (not necessarily the same one).
        let (mut def, mut neg, mut medium) = (None, None, None);
        for (i, f) in codes.iter().enumerate() {
            let has_neg = f.code.contains(';');
            if f.kind == "medium" {
                if f.default {
                    def = Some(i);
                    medium = Some(i);
                    if has_neg {
                        neg = Some(i);
                    }
                } else {
                    if (neg.is_none() || medium.is_none()) && has_neg {
                        neg = Some(i);
                    }
                    if medium.is_none() {
                        medium = Some(i);
                    }
                }
            } else {
                if def.is_none() && f.default {
                    def = Some(i);
                }
                if neg.is_none() && has_neg {
                    neg = Some(i);
                }
            }
        }
        let sym = self.default_currency().map_or("", |c| c.symbol);
        let p = scan_curr_format(codes[def.or(neg).unwrap_or(0)].code, 0, sym);
        let positive = match (p.blank.is_some(), p.sym < p.num) {
            (false, true) => 0,
            (false, false) => 1,
            (true, true) => 2,
            (true, false) => 3,
        };
        let Some(neg) = neg else {
            return (positive, 0);
        };
        let code = codes[neg].code;
        let start = code.chars().position(|c| c == ';').unwrap_or(0) + 1;
        let n = scan_curr_format(code, start, sym);
        let negative = match (n.blank.is_some(), n.sym < n.num) {
            (false, true) if n.par < n.sym => 0,
            (false, true) if n.sign < n.sym => 1,
            (false, true) if n.num < n.sign => 3,
            (false, true) => 2,
            (false, false) if n.par < n.num => 4,
            (false, false) if n.sign < n.num => 5,
            (false, false) if n.sym < n.sign => 7,
            (false, false) => 6,
            (true, true) if n.par < n.sym => 14,
            (true, true) if n.sign < n.sym => 9,
            (true, true) if n.num < n.sign => 12,
            (true, true) => 11,
            (true, false) if n.par < n.num => 15,
            (true, false) if n.sign < n.num => 8,
            (true, false) if n.sym < n.sign => 10,
            (true, false) => 13,
        };
        (positive, negative)
    }

    /// The built-in format code with `formatindex` `index`.
    pub fn format(&self, index: u16) -> Option<&'static FormatElement> {
        self.formats.iter().find(|f| f.index == index)
    }

    /// `LocaleDataWrapper::getDigitGrouping`: the sizes of the digit groups from the decimal
    /// separator leftwards, the last repeating, ending in 0.
    pub fn digit_grouping(&self) -> &'static [i32] {
        if matches!(self.country, "IN" | "BT") {
            &[3, 2, 0]
        } else {
            &[3, 0]
        }
    }

    /// The first character of a separator string, or `fallback`.
    fn first(s: &str, fallback: char) -> char {
        s.chars().next().unwrap_or(fallback)
    }

    /// The decimal separator as a character.
    pub fn decimal_char(&self) -> char {
        Self::first(self.decimal_sep, '.')
    }

    /// The thousands separator as a character.
    pub fn thousand_char(&self) -> char {
        Self::first(self.thousand_sep, ',')
    }

    /// Full day name for a weekday, 0 = Sunday.
    pub fn day_name(&self, weekday: usize, abbreviated: bool) -> &'static str {
        let d = &self.calendar().days[weekday % self.calendar().days.len()];
        if abbreviated { d.abbrev } else { d.full }
    }

    /// Month name, 0 = January.
    pub fn month_name(&self, month: usize, abbreviated: bool) -> &'static str {
        let m = &self.calendar().months[month % self.calendar().months.len()];
        if abbreviated { m.abbrev } else { m.full }
    }
}

/// All the locales this build carries.
pub fn locales() -> &'static [LocaleData] {
    generated::LOCALES
}

/// `en-US`, the locale every lookup falls back to.
pub fn en_us() -> &'static LocaleData {
    &generated::LOCALES[0]
}

/// The data for a language and country, falling back to the first locale of the language and
/// then to `en-US`, as `LocaleDataImpl` does.
pub fn locale(lang: &str, country: &str) -> &'static LocaleData {
    let all = generated::LOCALES;
    all.iter()
        .find(|l| l.lang == lang && l.country == country)
        .or_else(|| all.iter().find(|l| l.lang == lang))
        .unwrap_or_else(en_us)
}

/// The data for a BCP 47 tag such as `de-DE`.
pub fn locale_for_tag(tag: &str) -> &'static LocaleData {
    let mut parts = tag.split(['-', '_']);
    let lang = parts.next().unwrap_or("");
    let country = parts.next().unwrap_or("");
    locale(lang, country)
}

/// `MsLangId::convertIsoNamesToLanguage`: the `LanguageType` of a language and country, or
/// the language alone when the pair is unknown, or [`LANGUAGE_DONTKNOW`].
pub fn language_id(lang: &str, country: &str) -> u16 {
    let ids = generated::LANGUAGE_IDS;
    let lang_lc = lang.to_ascii_lowercase();
    let country_uc = country.to_ascii_uppercase();
    ids.iter()
        .find(|(_, l, c)| *l == lang_lc && *c == country_uc)
        .or_else(|| ids.iter().find(|(_, l, c)| *l == lang_lc && c.is_empty()))
        .or_else(|| ids.iter().find(|(_, l, _)| *l == lang_lc))
        .map(|(id, _, _)| *id)
        .unwrap_or(LANGUAGE_DONTKNOW)
}

/// `MsLangId::convertLanguageToLocale`: the language and country of a `LanguageType`, if known.
pub fn iso_names(id: u16) -> Option<(&'static str, &'static str)> {
    generated::LANGUAGE_IDS
        .iter()
        .find(|(i, _, _)| *i == id)
        .map(|(_, l, c)| (*l, *c))
}

/// The locale data for a `LanguageType`, with the same fallbacks as [`locale`].
pub fn locale_for_id(id: u16) -> &'static LocaleData {
    if id == LANGUAGE_SYSTEM || id == LANGUAGE_DONTKNOW {
        return en_us();
    }
    generated::LOCALES
        .iter()
        .find(|l| l.lang_id == id)
        .unwrap_or_else(|| match iso_names(id) {
            Some((l, c)) => locale(l, c),
            None => en_us(),
        })
}

/// Positions `LocaleDataWrapper::scanCurrFormatImpl` finds in a currency format code;
/// `usize::MAX` for not found, as AOO's `STRING_NOTFOUND` compares.
struct CurrScan {
    sign: usize,
    par: usize,
    num: usize,
    blank: Option<usize>,
    sym: usize,
}

fn scan_curr_format(code: &str, start: usize, sym: &str) -> CurrScan {
    const NOT_FOUND: usize = usize::MAX;
    let s: Vec<char> = code.chars().collect();
    let symc: Vec<char> = sym.chars().collect();
    let mut r = CurrScan {
        sign: NOT_FOUND,
        par: NOT_FOUND,
        num: NOT_FOUND,
        blank: None,
        sym: NOT_FOUND,
    };
    let mut in_section = 0;
    let mut quote = false;
    let mut p = start;
    while p < s.len() {
        let c = s[p];
        if quote {
            if c == '"' && s[p - 1] != '\\' {
                quote = false;
            }
        } else {
            match c {
                '"' if p == 0 || s[p - 1] != '\\' => quote = true,
                '"' => {}
                '-' if in_section == 0 && r.sign == NOT_FOUND => r.sign = p,
                '(' if in_section == 0 && r.par == NOT_FOUND => r.par = p,
                '0' | '#' if in_section == 0 && r.num == NOT_FOUND => r.num = p,
                '[' => in_section += 1,
                ']' if in_section > 0 => {
                    in_section -= 1;
                    if in_section == 0
                        && r.blank.is_none()
                        && r.sym != NOT_FOUND
                        && p + 1 < s.len()
                        && s[p + 1] == ' '
                    {
                        r.blank = Some(p + 1);
                    }
                }
                '$' if r.sym == NOT_FOUND && in_section > 0 && p > 0 && s[p - 1] == '[' => {
                    r.sym = p + 1;
                    if r.num != NOT_FOUND && p >= 2 && s[p - 2] == ' ' {
                        r.blank = Some(p - 2);
                    }
                }
                ';' if in_section == 0 => p = s.len(),
                '-' | '(' | '0' | '#' | ']' | '$' | ';' => {}
                _ => {
                    if in_section == 0 && r.sym == NOT_FOUND && !symc.is_empty() && s[p..].starts_with(&symc)
                    {
                        // The currency symbol not in [$...].
                        r.sym = p;
                        if r.blank.is_none() && p > 0 && s[p - 1] == ' ' {
                            r.blank = Some(p - 1);
                        }
                        p += symc.len() - 1;
                        if r.blank.is_none() && p + 2 < s.len() && s[p + 2] == ' ' {
                            r.blank = Some(p + 2);
                        }
                    }
                }
            }
        }
        p += 1;
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    // New tests: they pin the generated tables to values in AOO's locale XML.
    #[test]
    fn lookups() {
        let us = locale("en", "US");
        assert_eq!(us.lang_id, 0x0409);
        assert_eq!(us.format(0).map(|f| f.code), Some("General"));
        assert_eq!(us.compatibility_currency().map(|c| c.symbol), Some("$"));
        let de = locale_for_tag("de-DE");
        assert_eq!(de.decimal_sep, ",");
        assert_eq!(language_id("de", "DE"), 0x0407);
        assert_eq!(locale_for_id(0x0407).tag, "de-DE");
        assert_eq!(locale("xx", "YY").tag, "en-US");
        assert_eq!(locale("hi", "IN").digit_grouping(), &[3, 2, 0]);
    }
}
