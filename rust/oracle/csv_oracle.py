#!/usr/bin/env python3
"""Writes sheet.csv beside each spreadsheet's cells.json golden: the file Calc's Text CSV
filter saves (comma, double quote, UTF-8, contents as shown), headed by a line naming the sheet
it saved.

Needs a running AOO listening on a pipe, as numfmt_oracle.py describes.
Usage: csv_oracle.py AOO_PROGRAM_DIR [PIPE]
"""

import json
import subprocess
import sys
import tempfile
import tomllib
from pathlib import Path

HERE = Path(__file__).resolve().parent
RUST = HERE.parent
REPO = RUST.parent
GOLDEN = RUST / "tests" / "golden"


def main():
    program = Path(sys.argv[1])
    pipe = sys.argv[2] if len(sys.argv) > 2 else "nf1"
    with open(GOLDEN / "oracle.toml", "rb") as f:
        oracle = tomllib.load(f)
    docs = [d["path"] for d in oracle["doc"]
            if "cells.json" in d.get("golden", []) and d.get("status") == "ok"]
    with tempfile.TemporaryDirectory() as tmp:
        lst = Path(tmp) / "list.json"
        out = Path(tmp) / "out.json"
        lst.write_text(json.dumps([str(REPO / p) for p in docs]))
        subprocess.run([str(program / "python"), str(HERE / "aoo_csv.py"), pipe, str(lst), str(out)],
                       check=True)
        results = json.loads(out.read_text())
    for p in docs:
        r = results[str(REPO / p)]
        (GOLDEN / p / "sheet.csv").write_text(f"# sheet: {r['sheet']}\n" + r["csv"], encoding="utf-8")
    print(f"{len(docs)} documents")


main()
