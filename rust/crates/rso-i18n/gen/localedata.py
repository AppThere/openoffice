#!/usr/bin/env python3
"""Generates src/localedata/generated.rs from Apache OpenOffice's locale data.

    python3 rust/crates/rso-i18n/gen/localedata.py

Reads main/i18npool/source/localedata/data/<locale>.xml for the locales in LOCALES, follows their
ref= links the way i18npool's build does (an LC_FORMAT ref keeps the referring locale's own
replaceTo= currency), and writes the separators, reserved words, currencies, built-in format
codes and default Gregorian calendar of each as Rust statics. It also writes AOO's language id
table from main/i18npool/source/isolang/isolang.cxx, which maps the ids used in format codes like
[$-409] to locales. Run it again after changing LOCALES; CI checks nothing here, the output is
committed.
"""
import re
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
DATA = ROOT / "main" / "i18npool" / "source" / "localedata" / "data"
OUT = Path(__file__).resolve().parents[1] / "src" / "localedata" / "generated.rs"

# The locales the test corpus uses, then the most common others. Add here and rerun.
LOCALES = [
    "en_US", "en_GB", "de_DE", "de_AT", "de_CH", "fr_FR", "it_IT", "es_ES", "nl_NL", "pt_PT",
    "pt_BR", "sv_SE", "fi_FI", "da_DK", "nb_NO", "pl_PL", "ru_RU", "cs_CZ", "tr_TR", "he_IL",
    "ja_JP", "ko_KR", "zh_CN", "zh_TW", "zh_HK", "zh_MO", "zh_SG", "ar_SA", "ar_EG", "ar_LB",
    "ar_TN", "hi_IN", "th_TH", "la_VA",
]

_cache = {}


def doc(name):
    if name not in _cache:
        _cache[name] = ET.parse(DATA / f"{name}.xml").getroot()
    return _cache[name]


def section(name, tag):
    """The element `tag` of locale `name` after following ref= links, and the chain of
    elements that led there (the first is the locale's own)."""
    chain = []
    loc = name
    while True:
        el = doc(loc).find(tag)
        if el is None:
            return None, chain
        chain.append(el)
        ref = el.get("ref")
        if not ref:
            return el, chain
        loc = ref


def text(el, path, default=""):
    if el is None:
        return default
    e = el.find(path)
    return e.text if e is not None and e.text is not None else default


def rs(s):
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'


def lang_ids():
    defines = {}
    for h in (ROOT / "main" / "i18npool" / "inc" / "i18npool" / "lang.h",):
        # Drop comments first: lang.h keeps retired values in commented-out defines.
        body = re.sub(r"/\*.*?\*/", "", h.read_text(errors="replace"), flags=re.S)
        for m in re.finditer(r"#define\s+(LANGUAGE_\w+)\s+(0x[0-9A-Fa-f]+|\w+)", body):
            defines[m.group(1)] = m.group(2)

    def resolve(n, depth=0):
        v = defines.get(n)
        if v is None or depth > 5:
            return None
        return int(v, 16) if v.startswith("0x") else resolve(v, depth + 1)

    src = (ROOT / "main" / "i18npool" / "source" / "isolang" / "isolang.cxx").read_text(errors="replace")
    start = src.index("aImplIsoLangEntries[]")
    end = src.index("LANGUAGE_DONTKNOW", start)
    out = []
    for m in re.finditer(r'\{\s*(LANGUAGE_\w+)\s*,\s*"(\w*)"\s*,\s*"(\w*)"\s*\}', src[start:end]):
        v = resolve(m.group(1))
        if v is not None:
            out.append((v, m.group(2), m.group(3)))
    return out


def locale_data(name, ids):
    lang, country = name.split("_")
    ctype, _ = section(name, "LC_CTYPE")
    sep = ctype.find("Separators")
    misc, _ = section(name, "LC_MISC")
    rw = misc.find("ReservedWords") if misc is not None else None
    cur, _ = section(name, "LC_CURRENCY")
    currencies = []
    for c in cur.findall("Currency"):
        currencies.append(dict(
            id=text(c, "CurrencyID"), symbol=text(c, "CurrencySymbol"), bank=text(c, "BankSymbol"),
            name=text(c, "CurrencyName"), digits=int(text(c, "DecimalPlaces", "2")),
            default=c.get("default") == "true",
            compatible=c.get("usedInCompatibleFormatCodes") == "true",
            legacy=c.get("legacyOnly") == "true"))

    formats = []
    for tag in ("LC_FORMAT", "LC_FORMAT_1"):
        own = doc(name).find(tag)
        fmt, chain = section(name, tag)
        if fmt is None:
            continue
        rfrom = fmt.get("replaceFrom", "")
        rto = own.get("replaceTo", "") if own is not None else ""
        for fe in fmt.findall("FormatElement"):
            code = text(fe, "FormatCode")
            if rfrom:
                code = code.replace(rfrom, rto)
            formats.append(dict(
                code=code, usage=fe.get("usage"), index=int(fe.get("formatindex")),
                default=fe.get("default") == "true", kind=fe.get("type"),
                msgid=fe.get("msgid")))

    def find_cal(ref):
        """`ref` is a locale name and a calendar id, as in zh_CN_gregorian, or a calendar id alone."""
        parts = ref.split("_")
        if len(parts) >= 3:
            loc, cid = "_".join(parts[:2]), "_".join(parts[2:])
        else:  # a calendar of the same locale
            loc, cid = name, ref
        for c in section(loc, "LC_CALENDAR")[0].findall("Calendar"):
            if c.get("unoid") == cid:
                return c
        sys.exit(f"{name}: no calendar {ref}")

    def names(cal, item, idtag):
        el = cal.find(item[0])
        while el is not None and el.get("ref"):
            el = find_cal(el.get("ref")).find(item[0])
        return [(text(e, idtag), text(e, "DefaultAbbrvName"), text(e, "DefaultFullName"))
                for e in el.findall(item[1])] if el is not None else []

    cal_sec, _ = section(name, "LC_CALENDAR")
    calendars = []
    for cal in cal_sec.findall("Calendar"):
        cid, default = cal.get("unoid"), cal.get("default") == "true"
        while cal.get("ref"):
            cal = find_cal(cal.get("ref"))
        calendars.append(dict(
            id=cid, default=default,
            days=names(cal, ("DaysOfWeek", "Day"), "DayID"),
            months=names(cal, ("MonthsOfYear", "Month"), "MonthID"),
            eras=names(cal, ("Eras", "Era"), "EraID"),
            start_day=text(cal, "StartDayOfWeek/DayID", "sun"),
            min_days=int(text(cal, "MinimalDaysInFirstWeek", "1"))))

    lang_id = next((v for v, l, c in ids if l == lang and c == country), None)
    if lang_id is None:
        sys.exit(f"no language id for {name}")

    return dict(
        tag=f"{lang}-{country}", lang=lang, country=country, lang_id=lang_id,
        date_sep=text(sep, "DateSeparator"), thousand_sep=text(sep, "ThousandSeparator"),
        decimal_sep=text(sep, "DecimalSeparator"), time_sep=text(sep, "TimeSeparator"),
        time100sec_sep=text(sep, "Time100SecSeparator"), list_sep=text(sep, "ListSeparator"),
        ldow_sep=text(sep, "LongDateDayOfWeekSeparator"), lday_sep=text(sep, "LongDateDaySeparator"),
        lmonth_sep=text(sep, "LongDateMonthSeparator"), lyear_sep=text(sep, "LongDateYearSeparator"),
        am=text(ctype, "TimeAM"), pm=text(ctype, "TimePM"),
        true_word=text(rw, "trueWord"), false_word=text(rw, "falseWord"),
        quarters=[text(rw, f"quarter{i}Word") for i in range(1, 5)],
        quarter_abbrevs=[text(rw, f"quarter{i}Abbreviation") for i in range(1, 5)],
        currencies=currencies, formats=formats, calendars=calendars)


def main():
    ids = lang_ids()
    out = ["// @generated by gen/localedata.py from main/i18npool/source/localedata/data and",
           "// main/i18npool/source/isolang/isolang.cxx. Do not edit; rerun the script.",
           "",
           "use super::{Calendar, Currency, FormatElement, FormatUsage, LocaleData, Name};",
           "",
           "pub(super) static LOCALES: &[LocaleData] = &["]
    usage = {"FIXED_NUMBER": "FixedNumber", "FRACTION_NUMBER": "FractionNumber",
             "PERCENT_NUMBER": "PercentNumber", "SCIENTIFIC_NUMBER": "ScientificNumber",
             "CURRENCY": "Currency", "DATE": "Date", "TIME": "Time", "DATE_TIME": "DateTime"}
    for name in LOCALES:
        d = locale_data(name, ids)
        o = out.append
        o("    LocaleData {")
        for k in ("tag", "lang", "country"):
            o(f"        {k}: {rs(d[k])},")
        o(f"        lang_id: 0x{d['lang_id']:04x},")
        for k in ("date_sep", "thousand_sep", "decimal_sep", "time_sep", "time100sec_sep",
                  "list_sep", "am", "pm", "true_word", "false_word"):
            o(f"        {k}: {rs(d[k])},")
        o(f"        long_date_day_of_week_sep: {rs(d['ldow_sep'])},")
        o(f"        long_date_day_sep: {rs(d['lday_sep'])},")
        o(f"        long_date_month_sep: {rs(d['lmonth_sep'])},")
        o(f"        long_date_year_sep: {rs(d['lyear_sep'])},")
        o("        quarters: [" + ", ".join(rs(q) for q in d["quarters"]) + "],")
        o("        quarter_abbrevs: [" + ", ".join(rs(q) for q in d["quarter_abbrevs"]) + "],")
        o("        currencies: &[")
        for c in d["currencies"]:
            o(f"            Currency {{ id: {rs(c['id'])}, symbol: {rs(c['symbol'])}, bank_symbol: {rs(c['bank'])}, "
              f"name: {rs(c['name'])}, digits: {c['digits']}, default: {str(c['default']).lower()}, "
              f"compatible: {str(c['compatible']).lower()}, legacy_only: {str(c['legacy']).lower()} }},")
        o("        ],")
        o("        formats: &[")
        for f in d["formats"]:
            o(f"            FormatElement {{ index: {f['index']}, usage: FormatUsage::{usage[f['usage']]}, "
              f"default: {str(f['default']).lower()}, kind: {rs(f['kind'] or '')}, code: {rs(f['code'])} }},")
        o("        ],")
        o("        calendars: &[")
        for c in d["calendars"]:
            o("            Calendar {")
            o(f"                id: {rs(c['id'])},")
            o(f"                default: {str(c['default']).lower()},")
            for k in ("days", "months", "eras"):
                o(f"                {k}: &[")
                for i, a, fl in c[k]:
                    o(f"                    Name {{ id: {rs(i)}, abbrev: {rs(a)}, full: {rs(fl)} }},")
                o("                ],")
            o(f"                start_day_of_week: {rs(c['start_day'])},")
            o(f"                minimal_days_in_first_week: {c['min_days']},")
            o("            },")
        o("        ],")
        o("    },")
    out.append("];")
    out.append("")
    out.append("/// AOO's language ids with their ISO 639 language and ISO 3166 country, in isolang.cxx order.")
    out.append("pub(super) static LANGUAGE_IDS: &[(u16, &str, &str)] = &[")
    for v, l, c in ids:
        out.append(f"    (0x{v:04x}, {rs(l)}, {rs(c)}),")
    out.append("];")
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text("\n".join(out) + "\n", encoding="utf-8")
    print(f"wrote {OUT.relative_to(ROOT)}: {len(LOCALES)} locales, {len(ids)} language ids")


if __name__ == "__main__":
    main()
