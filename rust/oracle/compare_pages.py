#!/usr/bin/env python3
# Licensed to the Apache Software Foundation (ASF) under one or more contributor license
# agreements; see the NOTICE file. Licensed under the Apache License, Version 2.0.
"""Compares rso's PDF export of each Writer document with AOO's.

    python3 rust/oracle/run_oracle.py --aoo ... --scratch /tmp/rso-oracle   # AOO's PDFs
    cargo build --release -p rso-cli
    python3 rust/oracle/compare_pages.py --ref /tmp/rso-oracle [--only sw/qa] [--report out.md]

For every ODT in tests/corpus.toml with a PDF from AOO under --ref/<path>/document.pdf, it runs
`rso convert <doc> <tmp>.pdf` and reports:

  pages    the page count of each export
  sizes    whether every page has the same size (to 0.5 pt)
  starts   how many pages start with the same text, which shows where page breaks agree
  lines    the median distance between the baselines of matching lines on matching pages, in pt
  pixels   the share of pixels that differ, both drawn in grey at 50 dpi (--dpi)

Text comes from `pdftotext -bbox`, pixels from `pdftoppm` (poppler-utils) and Pillow. Fonts
must match for a fair comparison: run with RSO_FONT_PATH set to the fonts AOO used, and
RSO_NO_SYSTEM_FONTS=1, as rust/oracle/README.md shows.
"""

import argparse
import html
import os
import re
import statistics
import subprocess
import sys
import tempfile
import tomllib
from pathlib import Path

RUST = Path(__file__).resolve().parent.parent
REPO = RUST.parent


def lines_of(pdf: Path):
    """Each page's text lines as (baseline y, text), top to bottom."""
    out = subprocess.run(["pdftotext", "-bbox-layout", str(pdf), "-"],
                         capture_output=True, text=True).stdout
    pages = []
    for page in re.findall(r"<page .*?</page>", out, re.S):
        size = re.search(r'width="([\d.]+)" height="([\d.]+)"', page)
        lines = []
        for line in re.findall(r"<line.*?</line>", page, re.S):
            words = re.findall(r'<word xMin="[\d.]+" yMin="[\d.]+" xMax="[\d.]+" yMax="([\d.]+)">(.*?)</word>', line)
            if words:
                lines.append((float(words[0][0]), " ".join(html.unescape(w) for _, w in words)))
        lines.sort()
        pages.append(((float(size.group(1)), float(size.group(2))), lines))
    return pages


def norm(text: str) -> str:
    """Text without spaces or dots, so leader dots and spacing don't count."""
    return "".join(text.split()).replace(".", "").replace("\u2026", "")


def pixel_diff(ours: Path, ref: Path, dpi: int, tmp: Path) -> float | None:
    try:
        from PIL import Image, ImageChops
    except ImportError:
        return None
    a_dir, b_dir = tmp / "a", tmp / "b"
    for d, pdf in ((a_dir, ours), (b_dir, ref)):
        d.mkdir(exist_ok=True)
        for f in d.iterdir():
            f.unlink()
        subprocess.run(["pdftoppm", "-gray", "-r", str(dpi), str(pdf), str(d / "p")], check=True)
    a_files, b_files = sorted(a_dir.iterdir()), sorted(b_dir.iterdir())
    diffs = []
    for fa, fb in zip(a_files, b_files):
        a, b = Image.open(fa), Image.open(fb)
        if a.size != b.size:
            b = b.resize(a.size)
        d = ImageChops.difference(a, b).point(lambda v: 255 if v > 64 else 0)
        hist = d.histogram()
        diffs.append(hist[255] / (a.size[0] * a.size[1]))
    return statistics.mean(diffs) if diffs else None


def compare(doc: Path, ref_pdf: Path, rso: Path, dpi: int, tmp: Path) -> dict:
    ours_pdf = tmp / "ours.pdf"
    if ours_pdf.exists():
        ours_pdf.unlink()
    run = subprocess.run([str(rso), "convert", str(doc), str(ours_pdf)], capture_output=True, text=True,
                         timeout=600)
    if run.returncode != 0 or not ours_pdf.exists():
        return {"error": (run.stderr or "no PDF").strip().splitlines()[-1][:200]}
    ours, ref = lines_of(ours_pdf), lines_of(ref_pdf)
    n = min(len(ours), len(ref))
    sizes = all(abs(ours[i][0][0] - ref[i][0][0]) < 0.5 and abs(ours[i][0][1] - ref[i][0][1]) < 0.5
                for i in range(n))
    starts = 0
    deltas = []
    for i in range(n):
        o, r = ours[i][1], ref[i][1]
        if not o and not r:
            starts += 1
            continue
        if o and r and norm(o[0][1])[:12] == norm(r[0][1])[:12]:
            starts += 1
        # Pair lines by their text, in order, to measure how far baselines moved.
        j = 0
        for y, t in r:
            key = norm(t)[:16]
            if not key:
                continue
            for k in range(j, min(j + 4, len(o))):
                if norm(o[k][1])[:16] == key:
                    deltas.append(abs(o[k][0] - y))
                    j = k + 1
                    break
    return {
        "pages": (len(ours), len(ref)),
        "sizes": sizes,
        "starts": (starts, n),
        "lines": statistics.median(deltas) if deltas else None,
        "pixels": pixel_diff(ours_pdf, ref_pdf, dpi, tmp),
    }


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--ref", type=Path, required=True, help="the oracle's --scratch folder")
    ap.add_argument("--rso", type=Path, default=RUST / "target" / "release" / "rso")
    ap.add_argument("--only", default="", help="only documents whose path contains this")
    ap.add_argument("--dpi", type=int, default=50)
    ap.add_argument("--report", type=Path, help="also write the table as Markdown here")
    args = ap.parse_args()

    corpus = tomllib.loads((RUST / "tests" / "corpus.toml").read_text())["doc"]
    docs = [d["path"] for d in corpus if d["kind"] == "text" and d["path"].endswith(".odt")
            and args.only in d["path"]]
    rows, same_count = [], 0
    with tempfile.TemporaryDirectory(prefix="rso-compare-") as t:
        tmp = Path(t)
        for path in docs:
            ref_pdf = args.ref / path / "document.pdf"
            if not ref_pdf.exists():
                continue
            r = compare(REPO / path, ref_pdf, args.rso, args.dpi, tmp)
            rows.append((path, r))
            if "error" in r:
                line = f"error: {r['error']}"
            else:
                same_count += r["pages"][0] == r["pages"][1]
                lines = "-" if r["lines"] is None else f"{r['lines']:.2f}"
                pixels = "-" if r["pixels"] is None else f"{100 * r['pixels']:.2f}%"
                line = (f"pages {r['pages'][0]}/{r['pages'][1]}  sizes {'ok' if r['sizes'] else 'differ'}  "
                        f"starts {r['starts'][0]}/{r['starts'][1]}  lines {lines} pt  pixels {pixels}")
            print(f"{line}  {path}", flush=True)
    summary = f"{same_count} of {len(rows)} documents have the same page count as AOO."
    print(summary)
    if args.report:
        out = ["| Document | Pages (rso/AOO) | Sizes | Same page start | Baseline shift (pt) | Pixels differ |",
               "|---|---|---|---|---|---|"]
        for path, r in rows:
            if "error" in r:
                out.append(f"| {path} | error | | | | |")
                continue
            lines = "" if r["lines"] is None else f"{r['lines']:.2f}"
            pixels = "" if r["pixels"] is None else f"{100 * r['pixels']:.2f}%"
            out.append(f"| {path} | {r['pages'][0]}/{r['pages'][1]} | {'ok' if r['sizes'] else 'differ'} | "
                       f"{r['starts'][0]}/{r['starts'][1]} | {lines} | {pixels} |")
        out += ["", summary]
        args.report.write_text("\n".join(out) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
