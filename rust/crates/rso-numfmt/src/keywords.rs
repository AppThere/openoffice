//! Format code keywords and symbol types: `svl/nfkeytab.hxx`, `svl/nfsymbol.hxx` and the
//! keyword set-up of `ImpSvNumberformatScan` (`zforscan.cxx`).

use rso_i18n::localedata::LocaleData;

// `NfKeywordIndex`. Symbol types share the `short` space with keywords: keywords are
// positive, symbol types negative.
pub const NF_KEY_NONE: i16 = 0;
pub const NF_KEY_E: i16 = 1;
pub const NF_KEY_AMPM: i16 = 2;
pub const NF_KEY_AP: i16 = 3;
pub const NF_KEY_MI: i16 = 4;
pub const NF_KEY_MMI: i16 = 5;
pub const NF_KEY_M: i16 = 6;
pub const NF_KEY_MM: i16 = 7;
pub const NF_KEY_MMM: i16 = 8;
pub const NF_KEY_MMMM: i16 = 9;
pub const NF_KEY_H: i16 = 10;
pub const NF_KEY_HH: i16 = 11;
pub const NF_KEY_S: i16 = 12;
pub const NF_KEY_SS: i16 = 13;
pub const NF_KEY_Q: i16 = 14;
pub const NF_KEY_QQ: i16 = 15;
pub const NF_KEY_D: i16 = 16;
pub const NF_KEY_DD: i16 = 17;
pub const NF_KEY_DDD: i16 = 18;
pub const NF_KEY_DDDD: i16 = 19;
pub const NF_KEY_YY: i16 = 20;
pub const NF_KEY_YYYY: i16 = 21;
pub const NF_KEY_NN: i16 = 22;
pub const NF_KEY_NNNN: i16 = 23;
pub const NF_KEY_CCC: i16 = 24;
pub const NF_KEY_GENERAL: i16 = 25;
pub const NF_KEY_LASTOLDKEYWORD: i16 = NF_KEY_GENERAL;
pub const NF_KEY_NNN: i16 = 26;
pub const NF_KEY_WW: i16 = 27;
pub const NF_KEY_MMMMM: i16 = 28;
pub const NF_KEY_LASTKEYWORD: i16 = NF_KEY_MMMMM;
pub const NF_KEY_UNUSED4: i16 = 29;
pub const NF_KEY_QUARTER: i16 = 30;
pub const NF_KEY_TRUE: i16 = 31;
pub const NF_KEY_FALSE: i16 = 32;
pub const NF_KEY_BOOLEAN: i16 = 33;
pub const NF_KEY_COLOR: i16 = 34;
pub const NF_KEY_FIRSTCOLOR: i16 = 35;
pub const NF_KEY_BLACK: i16 = 35;
pub const NF_KEY_BLUE: i16 = 36;
pub const NF_KEY_GREEN: i16 = 37;
pub const NF_KEY_CYAN: i16 = 38;
pub const NF_KEY_RED: i16 = 39;
pub const NF_KEY_MAGENTA: i16 = 40;
pub const NF_KEY_BROWN: i16 = 41;
pub const NF_KEY_GREY: i16 = 42;
pub const NF_KEY_YELLOW: i16 = 43;
pub const NF_KEY_WHITE: i16 = 44;
pub const NF_KEY_LASTCOLOR: i16 = NF_KEY_WHITE;
pub const NF_KEY_LASTKEYWORD_SO5: i16 = NF_KEY_LASTCOLOR;
pub const NF_KEY_AAA: i16 = 45;
pub const NF_KEY_AAAA: i16 = 46;
pub const NF_KEY_EC: i16 = 47;
pub const NF_KEY_EEC: i16 = 48;
pub const NF_KEY_G: i16 = 49;
pub const NF_KEY_GG: i16 = 50;
pub const NF_KEY_GGG: i16 = 51;
pub const NF_KEY_R: i16 = 52;
pub const NF_KEY_RR: i16 = 53;
pub const NF_KEY_THAI_T: i16 = 54;
pub const NF_KEYWORD_ENTRIES_COUNT: usize = 55;

// `NfSymbolType`.
pub const SYM_STRING: i16 = -1;
pub const SYM_DEL: i16 = -2;
pub const SYM_BLANK: i16 = -3;
pub const SYM_STAR: i16 = -4;
pub const SYM_DIGIT: i16 = -5;
pub const SYM_DECSEP: i16 = -6;
pub const SYM_THSEP: i16 = -7;
pub const SYM_EXP: i16 = -8;
pub const SYM_FRAC: i16 = -9;
pub const SYM_EMPTY: i16 = -10;
pub const SYM_FRACBLANK: i16 = -11;
pub const SYM_COMMENT: i16 = -12;
pub const SYM_CURRENCY: i16 = -13;
pub const SYM_CURRDEL: i16 = -14;
pub const SYM_CURREXT: i16 = -15;
pub const SYM_CALENDAR: i16 = -16;
pub const SYM_CALDEL: i16 = -17;
pub const SYM_DATESEP: i16 = -18;
pub const SYM_TIMESEP: i16 = -19;
pub const SYM_TIME100SECSEP: i16 = -20;
pub const SYM_PERCENT: i16 = -21;

/// The ten colors `[BLACK]` … `[WHITE]` name, as `0xRRGGBB` (`StandardColor`).
pub const STANDARD_COLORS: [u32; 10] = [
    0x000000, // COL_BLACK
    0x0000FF, // COL_LIGHTBLUE
    0x00FF00, // COL_LIGHTGREEN
    0x00FFFF, // COL_LIGHTCYAN
    0xFF0000, // COL_LIGHTRED
    0xFF00FF, // COL_LIGHTMAGENTA
    0x808000, // COL_BROWN
    0x808080, // COL_GRAY
    0xFFFF00, // COL_YELLOW
    0xFFFFFF, // COL_WHITE
];

pub(crate) const ENGLISH_COLORS: [&str; 10] = [
    "BLACK", "BLUE", "GREEN", "CYAN", "RED", "MAGENTA", "BROWN", "GREY", "YELLOW", "WHITE",
];

/// The keyword table of a locale and the strings scanning needs with it.
#[derive(Debug, Clone)]
pub struct Keywords {
    pub kw: [String; NF_KEYWORD_ENTRIES_COUNT],
    /// `sNameStandardFormat`: the name of General as the locale writes it, such as `Standard`.
    pub name_standard: String,
    /// `sCurSymbol`: the compatibility currency symbol, such as `$`.
    pub cur_symbol: String,
    /// `sCurString`: the same in upper case.
    pub cur_string: String,
    /// `sCurAbbrev`: its bank symbol, such as `USD`.
    pub cur_abbrev: String,
}

/// `lcl_extractStandardGeneralName`.
fn extract_standard_general_name(code: &str) -> String {
    let chars: Vec<char> = code.chars().collect();
    let mut p = 0;
    let mut beg = 0;
    let mut md = false;
    let mut done = false;
    while p < chars.len() && !done {
        match chars[p] {
            '[' => md = true,
            ']' => {
                if md {
                    md = false;
                    beg = p + 1;
                }
            }
            ';' if !md => {
                done = true;
                p = p.wrapping_sub(1);
            }
            _ => {}
        }
        p = p.wrapping_add(1);
        if md {
            beg = p;
        }
    }
    if beg < p {
        chars[beg..p].iter().collect()
    } else {
        String::new()
    }
}

/// Upper case as `CharClass::upper` does it.
pub(crate) fn upper(s: &str) -> String {
    s.to_uppercase()
}

impl Keywords {
    /// `ImpSvNumberformatScan::SetDependentKeywords` for a locale.
    pub fn new(loc: &LocaleData) -> Self {
        let mut kw: [String; NF_KEYWORD_ENTRIES_COUNT] = std::array::from_fn(|_| String::new());
        let mut set = |i: i16, s: &str| kw[i as usize] = s.to_string();
        set(NF_KEY_E, "E");
        set(NF_KEY_AMPM, "AM/PM");
        set(NF_KEY_AP, "A/P");
        set(NF_KEY_MI, "M");
        set(NF_KEY_MMI, "MM");
        set(NF_KEY_S, "S");
        set(NF_KEY_SS, "SS");
        set(NF_KEY_Q, "Q");
        set(NF_KEY_QQ, "QQ");
        set(NF_KEY_NN, "NN");
        set(NF_KEY_NNN, "NNN");
        set(NF_KEY_NNNN, "NNNN");
        set(NF_KEY_WW, "WW");
        set(NF_KEY_CCC, "CCC");

        let id = loc.lang_id;
        let name_standard = loc
            .format(0)
            .map(|f| extract_standard_general_name(f.code))
            .unwrap_or_default();
        set(NF_KEY_GENERAL, &upper(&name_standard));
        set(NF_KEY_AAA, "AAA");
        set(NF_KEY_AAAA, "AAAA");
        set(NF_KEY_EC, "E");
        set(NF_KEY_EEC, "EE");
        set(NF_KEY_G, "G");
        set(NF_KEY_GG, "GG");
        set(NF_KEY_GGG, "GGG");
        set(NF_KEY_R, "R");
        set(NF_KEY_RR, "RR");
        set(NF_KEY_THAI_T, if id == 0x041E { "T" } else { "t" });

        const GERMAN: &[u16] = &[0x0407, 0x0807, 0x0C07, 0x1007, 0x1407];
        const ITALIAN: &[u16] = &[0x0410, 0x0810];
        const FRENCH: &[u16] = &[0x040C, 0x080C, 0x0C0C, 0x100C, 0x140C, 0x180C];
        const FINNISH: u16 = 0x040B;
        const PORTUGUESE: &[u16] = &[0x0816, 0x0416];
        const SPANISH: &[u16] = &[
            0x0C0A, 0x040A, 0x080A, 0x100A, 0x140A, 0x180A, 0x1C0A, 0x200A, 0x240A, 0x280A, 0x2C0A, 0x300A,
            0x340A, 0x380A, 0x3C0A, 0x400A, 0x440A, 0x480A, 0x4C0A, 0x500A,
        ];
        const DUTCH: &[u16] = &[0x0413, 0x0813];
        const NORDIC_T: &[u16] = &[0x040B, 0x041D, 0x081D, 0x0406, 0x0014, 0x0414, 0x0814];

        if GERMAN.contains(&id) {
            for (i, s) in [
                (NF_KEY_M, "M"),
                (NF_KEY_MM, "MM"),
                (NF_KEY_MMM, "MMM"),
                (NF_KEY_MMMM, "MMMM"),
                (NF_KEY_MMMMM, "MMMMM"),
                (NF_KEY_H, "H"),
                (NF_KEY_HH, "HH"),
                (NF_KEY_D, "T"),
                (NF_KEY_DD, "TT"),
                (NF_KEY_DDD, "TTT"),
                (NF_KEY_DDDD, "TTTT"),
                (NF_KEY_YY, "JJ"),
                (NF_KEY_YYYY, "JJJJ"),
                (NF_KEY_BOOLEAN, "LOGISCH"),
                (NF_KEY_COLOR, "FARBE"),
                (NF_KEY_BLACK, "SCHWARZ"),
                (NF_KEY_BLUE, "BLAU"),
                (NF_KEY_GREEN, "GR\u{dc}N"),
                (NF_KEY_CYAN, "CYAN"),
                (NF_KEY_RED, "ROT"),
                (NF_KEY_MAGENTA, "MAGENTA"),
                (NF_KEY_BROWN, "BRAUN"),
                (NF_KEY_GREY, "GRAU"),
                (NF_KEY_YELLOW, "GELB"),
                (NF_KEY_WHITE, "WEISS"),
            ] {
                set(i, s);
            }
        } else {
            let days = if ITALIAN.contains(&id) {
                set(NF_KEY_G, "X");
                set(NF_KEY_GG, "XX");
                set(NF_KEY_GGG, "XXX");
                ["G", "GG", "GGG", "GGGG"]
            } else if FRENCH.contains(&id) {
                ["J", "JJ", "JJJ", "JJJJ"]
            } else if id == FINNISH {
                ["P", "PP", "PPP", "PPPP"]
            } else {
                ["D", "DD", "DDD", "DDDD"]
            };
            for (k, s) in [NF_KEY_D, NF_KEY_DD, NF_KEY_DDD, NF_KEY_DDDD]
                .into_iter()
                .zip(days)
            {
                set(k, s);
            }
            let months = if id == FINNISH {
                ["K", "KK", "KKK", "KKKK", "KKKKK"]
            } else {
                ["M", "MM", "MMM", "MMMM", "MMMMM"]
            };
            for (k, s) in [NF_KEY_M, NF_KEY_MM, NF_KEY_MMM, NF_KEY_MMMM, NF_KEY_MMMMM]
                .into_iter()
                .zip(months)
            {
                set(k, s);
            }
            let years = if ITALIAN.contains(&id)
                || FRENCH.contains(&id)
                || PORTUGUESE.contains(&id)
                || SPANISH.contains(&id)
            {
                set(NF_KEY_AAA, "OOO");
                set(NF_KEY_AAAA, "OOOO");
                ["AA", "AAAA"]
            } else if DUTCH.contains(&id) {
                ["JJ", "JJJJ"]
            } else if id == FINNISH {
                ["VV", "VVVV"]
            } else {
                ["YY", "YYYY"]
            };
            set(NF_KEY_YY, years[0]);
            set(NF_KEY_YYYY, years[1]);
            let hours = if DUTCH.contains(&id) {
                ["U", "UU"]
            } else if NORDIC_T.contains(&id) {
                ["T", "TT"]
            } else {
                ["H", "HH"]
            };
            set(NF_KEY_H, hours[0]);
            set(NF_KEY_HH, hours[1]);
            set(NF_KEY_BOOLEAN, "BOOLEAN");
            set(NF_KEY_COLOR, "COLOR");
            for (k, s) in (NF_KEY_FIRSTCOLOR..=NF_KEY_LASTCOLOR).zip(ENGLISH_COLORS) {
                set(k, s);
            }
        }
        let t = upper(loc.true_word);
        set(NF_KEY_TRUE, if t.is_empty() { "sal_True" } else { &t });
        let f = upper(loc.false_word);
        set(NF_KEY_FALSE, if f.is_empty() { "sal_False" } else { &f });

        let (cur_symbol, cur_abbrev) = loc
            .compatibility_currency()
            .map(|c| (c.symbol.to_string(), c.bank_symbol.to_string()))
            .unwrap_or_default();
        Keywords {
            kw,
            name_standard,
            cur_string: upper(&cur_symbol),
            cur_symbol,
            cur_abbrev,
        }
    }

    /// The keyword text of an index.
    pub fn get(&self, i: i16) -> &str {
        &self.kw[i as usize]
    }

    /// `IsAmbiguousE`.
    pub fn is_ambiguous_e(&self, key: i16) -> bool {
        (key == NF_KEY_EC || key == NF_KEY_E) && self.kw[NF_KEY_EC as usize] == self.kw[NF_KEY_E as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rso_i18n::localedata::locale;

    #[test]
    fn german_and_english() {
        let de = Keywords::new(locale("de", "DE"));
        assert_eq!(de.get(NF_KEY_GENERAL), "STANDARD");
        assert_eq!(de.get(NF_KEY_DD), "TT");
        assert_eq!(de.get(NF_KEY_TRUE), "WAHR");
        let us = Keywords::new(locale("en", "US"));
        assert_eq!(us.get(NF_KEY_GENERAL), "GENERAL");
        assert_eq!(us.cur_symbol, "$");
        assert_eq!(extract_standard_general_name("[NatNum1]General;x"), "General");
    }
}
