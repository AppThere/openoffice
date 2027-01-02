//! Locale data: separators, keywords, currencies, built-in format codes and calendar names.
//!
//! The tables are generated from AOO's `main/i18npool/source/localedata/data/*.xml` by
//! `gen/localedata.py`; this module holds the types and the lookups that AOO's
//! `LocaleDataWrapper` and `MsLangId` provide.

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
        self.calendars.iter().find(|c| c.default).unwrap_or(&self.calendars[0])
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
