#!/usr/bin/env python3
"""Builds rust/tests/golden/numfmt/aoo.json.gz: how Apache OpenOffice's Calc shows numbers and
strings with format codes, for every built-in format code of the locales rso-i18n carries and for
a list of hand-picked codes.

Needs a running AOO listening on a pipe:
    soffice -headless -invisible -nologo -norestore -nofirststartwizard -nodefault \
        -env:UserInstallation=file:///tmp/aoo-profile "-accept=pipe,name=nf1;urp;"
Usage: numfmt_oracle.py AOO_PROGRAM_DIR [PIPE]
"""

import gzip
import importlib.util
import json
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
RUST = HERE.parent
OUT = RUST / "tests" / "golden" / "numfmt" / "aoo.json.gz"

spec = importlib.util.spec_from_file_location(
    "localedata", RUST / "crates" / "rso-i18n" / "gen" / "localedata.py")
localedata = importlib.util.module_from_spec(spec)
spec.loader.exec_module(localedata)

# Values every built-in code is shown with: signs, fractions, rounding edges, a date with a
# time, tiny and large magnitudes.
VALUES = [0.0, 1.0, -1.0, 0.5, -0.5, 12.5, 1234.5678, -1234.5678, 0.125, 37623.75,
          1e-05, 123456789.123, 0.999999, 41000.5]

# Hand-picked codes, shown in en-US unless a locale is given.
CUSTOM = [
    "General", "0", "0.00", "#,##0", "#,##0.00", "#,###.00", "0.0,", "#,##0,,", "#,", "0.000",
    "00000", "#.##", "#,##0.00_);(#,##0.00)", "#,##0.00;[RED]-#,##0.00", "0.00_);[RED](0.00)",
    "0%", "0.00%", "0.00E+00", "##0.0E+0", "0E-00", "# ?/?", "# ??/??", "# ???/???", "?/?",
    "# ?/4", "0 ?/100", "# ????/????", "@", "\"x\"@\" y\"", "0;-0;\"zero\";\"text:\"@",
    "[<0]\"neg\";[>10]\"big\";0", "[>=100]0.0;[<=-100]-0.0;0.00", "[=1]\"one\";0",
    "[RED]0;[BLUE]-0", "0.00 \"units\"", "\\$0.00", "0*-", "_-0_-", "??0.0?",
    "[$$-409]#,##0.00", "[$€-407]#,##0.00", "#,##0.00 [$CHF-807]", "-#,##0.--", "#,##0.00 CCC",
    "MM/DD/YY", "MM/DD/YYYY", "DD.MM.YYYY", "YYYY-MM-DD", "M/D/YY", "D-MMM-YY", "MMM D, YYYY",
    "MMMM D, YYYY", "NNNN MMMM DD, YYYY", "NN DD MMM YY", "DDD, MMM D", "DDDD", "MMMMM", "WW",
    "Q", "QQ", "YYYY QQ", "GGGEE", "[~buddhist]YYYY", "HH:MM", "HH:MM:SS", "H:MM AM/PM",
    "HH:MM:SS AM/PM", "HH:MM A/P", "[HH]:MM:SS", "[MM]:SS", "[SS]", "MM:SS.00", "HH:MM:SS.000",
    "MM/DD/YYYY HH:MM:SS", "YYYY-MM-DD HH:MM:SS.00", "DD/MM/YY HH:MM AM/PM", "[HH]:MM",
    "BOOLEAN", "TRUE;TRUE;FALSE", "[NatNum1]0", "[DBNum1]General", "[$-409]General",
    "[NatNum1][$-804]#,##0.00", "[NatNum2][$-404]0.00", "[NatNum1][$-41E]0", "[NatNum1][$-439]0",
    "[DBNum1][$-804]General", "[DBNum2][$-411]General", "[NatNum1][$-411]YYYY/MM/DD",
    "[NatNum1][$-804]YYYY\"年\"M\"月\"D\"日\"", "[$-F800]DDDD, MMMM DD, YYYY",
    "#,##0.00 ?/?", "[", "0.00.00", "yyyy-mm-dd", "hh:mm", "0;;", ";;;", "0;", "#,##0;",
]

# Codes in other locales: each locale's own keywords and separators.
CUSTOM_LOCALE = [
    ("de-DE", ["TT.MM.JJJJ", "#.##0,00", "#,##0.00 [$€-407]", "TTTT, T. MMMM JJJJ", "WAHR;WAHR;FALSCH",
               "Standard", "0,00E+00", "# ?/?", "HH:MM:SS", "[ROT]0,00;[BLAU]-0,00"]),
    ("fr-FR", ["JJ/MM/AAAA", "# ##0,00", "Standard", "# ##0,00 [$€-40C]"]),
    ("ja-JP", ["[DBNum1]General", "[NatNum1]YYYY/MM/DD", "GE.MM.DD", "YYYY年M月D日", "[NatNum4]0"]),
    ("zh-CN", ["[DBNum1]General", "[NatNum1]0", "YYYY\"年\"M\"月\"D\"日\"", "#,##0"]),
    ("ko-KR", ["[DBNum1]General", "[NatNum1]0", "YYYY-MM-DD"]),
    ("th-TH", ["[NatNum1]0.00", "t0", "D/M/YYYY"]),
    ("hi-IN", ["#,##,##0.00", "[NatNum1]0"]),
    ("ar-EG", ["[NatNum1]0.00", "#,##0.00"]),
    ("ru-RU", ["ДД.ММ.ГГГГ", "# ##0,00", "Основной"]),
    ("pt-BR", ["DD/MM/AAAA", "#.##0,00", "Geral"]),
]

CUSTOM_VALUES = VALUES + [-0.0, 0.333333333333333, 1e15, 1.5e20, 2.5e-07, 100.0, 1.0 / 3.0,
                          -10.0, 1.0, 0.000123, 99999.999, 0.75]

TEXTS = ["hi", "12", "text with ; semicolon"]


def tag(name):
    lang, country = name.split("_")
    return f"{lang}-{country}"


def cases():
    out = []
    ids = localedata.lang_ids()
    for name in localedata.LOCALES:
        data = localedata.locale_data(name, ids)
        seen = set()
        for f in data["formats"]:
            code = f["code"]
            if code in seen:
                continue
            seen.add(code)
            for v in VALUES:
                out.append({"code": code, "locale": tag(name), "value": v, "group": name})
    for code in CUSTOM:
        for v in CUSTOM_VALUES:
            out.append({"code": code, "locale": "en-US", "value": v, "group": "custom"})
        for t in TEXTS:
            out.append({"code": code, "locale": "en-US", "string": t, "group": "custom"})
    for loc, codes in CUSTOM_LOCALE:
        for code in codes:
            for v in CUSTOM_VALUES:
                out.append({"code": code, "locale": loc, "value": v, "group": "custom-" + loc})
    return out


def main():
    program = Path(sys.argv[1])
    pipe = sys.argv[2] if len(sys.argv) > 2 else "nf1"
    with tempfile.TemporaryDirectory() as tmp:
        cpath = Path(tmp) / "cases.json"
        opath = Path(tmp) / "out.json"
        cpath.write_text(json.dumps(cases(), ensure_ascii=False), encoding="utf-8")
        subprocess.run([str(program / "python"), str(HERE / "aoo_numfmt.py"), pipe, str(cpath),
                        str(opath)], check=True)
        res = json.loads(opath.read_text(encoding="utf-8"))["cases"]
    OUT.parent.mkdir(parents=True, exist_ok=True)
    body = json.dumps(res, ensure_ascii=False, indent=0, sort_keys=True).encode("utf-8")
    OUT.write_bytes(gzip.compress(body, mtime=0))
    print(f"{len(res)} cases -> {OUT}")


if __name__ == "__main__":
    main()
