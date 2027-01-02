#!/usr/bin/env python3
"""Builds rust/tests/golden/numfmt/input.json.gz: what Apache OpenOffice's number formatter
reads in typed text (SvNumberFormatter::IsNumberFormat), in several locales and into cells with
several formats. Records the day it ran, since input without a year takes today's.

Needs a running AOO listening on a pipe, as numfmt_oracle.py does.
Usage: input_oracle.py AOO_PROGRAM_DIR [PIPE]
"""

import gzip
import json
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
OUT = HERE.parent / "tests" / "golden" / "numfmt" / "input.json.gz"

# Typed into General in every locale.
COMMON = [
    "0", "1", "-1", "+1", "12", "1.5", "1,5", "-1.5", "-1,5", "1,234", "1.234", "1,234.5",
    "1.234,5", "1 234", "1 234,5", "12,345,678", "12.345.678", "1,23", "1.23.4", "(12)", "-(12)",
    "12-", "1e3", "1E3", "1.5e-3", "1,5E-3", "-2.5E+10", "1e", "e3", "1e400", "50%", "12.5%",
    "-3%", "%", "1/2", "3 1/4", "-3 1/4", "1/0", "22/7", "1 1/2/3", "TRUE", "false", "True",
    "WAHR", "VRAI", "$12", "$-12", "-$12", "($12)", "12$", "€5", "5 €", "5€", "£3.50", "¥100",
    "12:30", "12:30:45", "12:30:45.5", "25:00", "-1:30", "1:2:3", "12:30 PM", "12:30 AM",
    "12:30PM", "1 pm", "12:61", "0:0:0.001", "1/2/2020", "2/1/2020", "13/1/2020", "1/13/2020",
    "31/12/99", "12/31/99", "1.2.2020", "13.1.2020", "2020-01-02", "2020-1-2", "2020/1/2",
    "2020-13-01", "2020-01-02 12:30", "2020-01-02T12:30:45", "1/2/2020 12:30", "1.2.2020 12:30",
    "1/2", "2/1", "13/1", "1.2.", "1.2", "31.12.", "Jan 5", "5 Jan", "5 January 2020",
    "January 5, 2020", "Jan 5 2020", "5-Jan-2020", "5. Januar 2020", "5 janvier 2020",
    "Dec-99", "Sept 3", "Mon, Jan 5 2020", "Monday January 5", "3 Mär", "29/2/2019",
    "29/2/2020", "1/1/1", "1/1/10000", "0/0/0", "1582-10-10", "1582-10-15", " 12 ", "12 ", "",
    " ", "abc", "12abc", "1-2", "1-2-3", "-", "+", "--1", "1..2", ".5", "5.", ",5", "0x10",
    "١٢٣", "１２３", "12 345 678,9",
]
LOCALES = ["en-US", "en-GB", "de-DE", "de-CH", "fr-FR", "it-IT", "es-ES", "nl-NL", "pt-BR",
           "sv-SE", "pl-PL", "ru-RU", "cs-CZ", "tr-TR", "ja-JP", "ko-KR", "zh-CN", "ar-EG",
           "hi-IN", "th-TH"]

# Typed into a cell with a format, in en-US unless a locale is given.
FORMATTED = [
    ("0.00%", ["5", "5%", "0.5", "-5", "1/2", "12:30"]),
    ("# ?/?", ["1/2", "0.5", "3 1/4", "1/2/2020"]),
    ("[$€-407] #,##0.00", ["5", "€5", "5 €", "$5", "1.234,5"]),
    ("#,##0.00 [$€-407]", ["5 €", "-5 €", "(5 €)"]),
    ("$#,##0.00;($#,##0.00)", ["$5", "($5)", "-$5", "(5)", "5"]),
    ("0.00;-0.00;\"zero\"", ["zero", "-1", "1"]),
    ("0.00;[RED]0.00", ["-1", "1"]),
    ("0;\"minus \"0", ["minus 5", "-5"]),
    ("DD.MM.YYYY", ["1.2.2020", "1/2/2020", "2020-01-02", "13.1", "5"]),
    ("MM/DD/YY", ["1/2/20", "13/1/20", "1/2"]),
    ("YYYY-MM-DD", ["2020-1-2", "1/2/2020", "20-1-2"]),
    ("DD/MM/YYYY", ["1/2/2020", "13/1/2020", "1/13/2020"]),
    ("MMM D, YYYY", ["Jan 5, 2020", "5 Jan 2020", "1/5/2020"]),
    ("HH:MM:SS", ["12:30", "1:2:3", "25:00", "0.5"]),
    ("[HH]:MM", ["25:30", "100:00", "-1:30"]),
    ("MM:SS.00", ["1:30.5", "90.5", "1:30"]),
    ("HH:MM AM/PM", ["1:30 PM", "13:30", "1:30"]),
    ("DD.MM.YYYY HH:MM", ["1.2.2020 12:30", "1.2.2020", "12:30"]),
    ("0.00E+00", ["1e3", "1000", "5%"]),
    ("@", ["5", "1/2"]),
    ("BOOLEAN", ["TRUE", "1", "0"]),
    ("\"abc\"0", ["abc5", "5"]),
    ("0\" kg\"", ["5 kg", "5"]),
]
FORMATTED_LOCALE = [
    ("de-DE", "TT.MM.JJJJ", ["1.2.2020", "1.2.", "13.1.20", "2020-01-02", "1/2/2020"]),
    ("de-DE", "#.##0,00 €", ["5 €", "5,5 €", "-5 €"]),
    ("fr-FR", "JJ/MM/AAAA", ["1/2/2020", "13/1", "1.2.2020"]),
    ("ja-JP", "YYYY/MM/DD", ["2020/1/2", "R2/1/2", "1/2"]),
    ("en-GB", "DD/MM/YYYY", ["1/2/2020", "2/1", "13/1/2020"]),
]


def cases():
    out = []
    for loc in LOCALES:
        for s in COMMON:
            out.append({"detect": s, "locale": loc, "group": "input"})
    for code, inputs in FORMATTED:
        for s in inputs:
            out.append({"detect": s, "locale": "en-US", "code": code, "group": "input"})
    for loc, code, inputs in FORMATTED_LOCALE:
        for s in inputs:
            out.append({"detect": s, "locale": loc, "code": code, "group": "input"})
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
        res = json.loads(opath.read_text(encoding="utf-8"))
    OUT.parent.mkdir(parents=True, exist_ok=True)
    body = json.dumps(res, ensure_ascii=False, indent=0, sort_keys=True).encode("utf-8")
    OUT.write_bytes(gzip.compress(body, mtime=0))
    print(f"{len(res['cases'])} cases -> {OUT}")


if __name__ == "__main__":
    main()
