#!/usr/bin/env python3
"""Checks that ODT files saved by `rso` open unchanged in an office suite.

    python3 rust/oracle/check_open_unchanged.py --office /usr/bin/soffice
    python3 rust/oracle/check_open_unchanged.py --aoo /opt/aoo/opt/openoffice4/program

For every Writer document in tests/corpus.toml (.odt and .ott) it:
  1. round-trips the file through `rso convert` (open, then save as ODT);
  2. compares our saved content.xml and styles.xml with the original's;
  3. has the office export the original and our file to plain text, which must match exactly;
  4. has the office save both again as ODT and compares those the same way as in step 2.

Comparisons are canonical: attributes sorted, runs of whitespace collapsed and trimmed (ODF
treats a run as one space, and none at a paragraph's start), made-up ids (xml:id, index marks)
replaced, and zero-width marks that stand side by side sorted. LibreOffice moves some marks
around within a paragraph from one save to the next, so in step 4 only which paragraph holds a
mark counts; steps 2 and 3 still check exact positions. Where step 4 still differs, the office
saves the original a second time, and lines that differ between its own two saves don't count.

LibreOffice is driven with --convert-to. AOO's --convert-to waits forever when headless here, so
for AOO the script drives it over UNO with aoo_export.py, as run_oracle.py does.

Exits 1 if any document that the office opens in its original form fails a check. Documents
that the office can't open at all are listed, not failed.
"""

import argparse
import os
import difflib
import hashlib
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib
import zipfile
from pathlib import Path
from xml.etree import ElementTree as ET

RUST = Path(__file__).resolve().parent.parent
REPO = RUST.parent
XML_ID = "{http://www.w3.org/XML/1998/namespace}id"
TEXT = "{urn:oasis:names:tc:opendocument:xmlns:text:1.0}"
# Marks with no content of their own, which an office may write in any order at one position.
MARKS = {TEXT + n for n in (
    "bookmark", "bookmark-start", "bookmark-end", "reference-mark", "reference-mark-start",
    "reference-mark-end", "toc-mark", "toc-mark-start", "toc-mark-end", "alphabetical-index-mark",
    "alphabetical-index-mark-start", "alphabetical-index-mark-end", "user-index-mark",
    "user-index-mark-start", "user-index-mark-end", "bibliography-mark", "change", "change-start",
    "change-end", "soft-page-break")}

PARTS = ("content.xml", "styles.xml")
OFFICE = "{urn:oasis:names:tc:opendocument:xmlns:office:1.0}"
STYLE_NAME = "{urn:oasis:names:tc:opendocument:xmlns:style:1.0}name"


def canon(data: bytes, loose: bool = False) -> list[str]:
    """One line per element and text run. With `loose`, the zero-width marks in a paragraph are
    listed at its end, sorted, so only which paragraph holds them counts, not where in it."""
    root = ET.fromstring(data)
    ids = {}
    for e in root.iter():
        v = e.attrib.get(XML_ID)
        if v is not None and v not in ids:
            ids[v] = f"ID{len(ids)}"
        if e.tag in MARKS and TEXT + "id" in e.attrib:
            # An index mark's start and end share a made-up id; only that they pair up counts.
            ids.setdefault(e.attrib[TEXT + "id"], "MARK")

    def text(s):
        return " ".join(s.split()) if s else ""

    def lines(e, depth, sink=None):
        attrs = " ".join(f"{k}={ids.get(v, v)!r}" for k, v in sorted(e.attrib.items()))
        out = ["  " * depth + f"<{e.tag} {attrs}>"]
        if text(e.text):
            out.append("  " * depth + "  T:" + text(e.text))
        if loose and e.tag in (TEXT + "p", TEXT + "h"):
            sink = []
        run = []  # side-by-side marks, each as its lines
        for c in e:
            block = lines(c, depth + 1, sink)
            if sink is not None and c.tag in MARKS:
                sink.append([line.strip() for line in block])
                block = []
                if text(c.tail):
                    out.append("  " * depth + "  T:" + text(c.tail))
                continue
            if c.tag in MARKS and not text(c.tail):
                run.append(block)
                continue
            for b in sorted(run):
                out += b
            run = []
            out += block
            if text(c.tail):
                out.append("  " * depth + "  T:" + text(c.tail))
        for b in sorted(run):
            out += b
        if e.tag == OFFICE + "automatic-styles":
            # Renamed by content above, so their order no longer means anything.
            head, rest = out[:1], out[1:]
            blocks, cur = [], []
            for line in rest:
                if line.startswith("  " * (depth + 1) + "<") and cur:
                    blocks.append(cur)
                    cur = []
                cur.append(line)
            if cur:
                blocks.append(cur)
            out = head + [line for b in sorted(blocks) for line in b]
        if loose and e.tag in (TEXT + "p", TEXT + "h"):
            for b in sorted(sink):
                out += ["  " * depth + "  M:" + line for line in b]
        return out

    # An office numbers automatic styles (P1, T3, L5) in whatever order it meets them, so name
    # each by what it holds instead. A style can point at another (a list style), hence rounds.
    autos = [c for a in root.iter(OFFICE + "automatic-styles") for c in a if STYLE_NAME in c.attrib]
    own_name = re.compile(re.escape(STYLE_NAME) + r"='[^']*' ?")
    for _ in range(3):
        sigs = {}
        for st in autos:
            body = [line.strip() for line in lines(st, 0)]
            body[0] = own_name.sub("", body[0], count=1)
            digest = hashlib.sha1("\n".join(body).encode()).hexdigest()[:12]
            sigs[st.attrib[STYLE_NAME]] = "AUTO-" + digest
        ids.update(sigs)

    return lines(root, 0)


def differences(a: Path, b: Path, loose: bool = False) -> list[str]:
    za, zb = zipfile.ZipFile(a), zipfile.ZipFile(b)
    out = []
    for part in PARTS:
        x, y = canon(za.read(part), loose), canon(zb.read(part), loose)
        out += [line for line in difflib.unified_diff(x, y, lineterm="", n=0)
                if line[:1] in "+-" and line[:3] not in ("+++", "---")]
    return out


def office_convert(office: str, profile: Path, target: str, outdir: Path, files: list[Path]):
    outdir.mkdir(parents=True, exist_ok=True)
    # One call per small batch: an office that hangs on one file then costs only that batch.
    for i in range(0, len(files), 10):
        subprocess.run(
            [office, f"-env:UserInstallation={profile.as_uri()}", "--headless", "--norestore",
             "--convert-to", target, "--outdir", str(outdir), *map(str, files[i:i + 10])],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=900, check=False)


def aoo_convert(office, program: Path, txt_dir: Path, odt_dir: Path, files: list[Path]):
    """Text and ODT copies of each file from AOO, over UNO (see run_oracle.py)."""
    txt_dir.mkdir(parents=True, exist_ok=True)
    odt_dir.mkdir(parents=True, exist_ok=True)
    for f in files:
        out = Path(tempfile.mkdtemp(prefix="aoo-out-"))
        try:
            subprocess.run([str(program / "python"), str(Path(__file__).parent / "aoo_export.py"),
                            office.pipe, str(f), "text", str(out), "nopdf"],
                           capture_output=True, timeout=600, check=True)
            shutil.copyfile(out / "text.txt", txt_dir / f"{f.stem}.txt")
            shutil.copyfile(out / "roundtrip.odt", odt_dir / f"{f.stem}.odt")
        except (subprocess.SubprocessError, OSError):
            office.restart()  # this file counts as not opened
        finally:
            shutil.rmtree(out, ignore_errors=True)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    which_office = ap.add_mutually_exclusive_group(required=True)
    which_office.add_argument("--office", help="path to LibreOffice's soffice")
    which_office.add_argument("--aoo", type=Path, help="AOO's program/ directory")
    ap.add_argument("--rso", default=str(RUST / "target/release/rso"), help="path to rso")
    ap.add_argument("--scratch", help="work folder (default: a new temporary one)")
    ap.add_argument("--show", type=int, default=0, help="print this many differing lines each")
    args = ap.parse_args()

    corpus = tomllib.loads((RUST / "tests/corpus.toml").read_text())["doc"]
    docs = [d["path"] for d in corpus if d["kind"] == "text" and d["path"].endswith((".odt", ".ott"))]
    work = Path(args.scratch or tempfile.mkdtemp(prefix="rso-open-"))
    for sub in ("orig", "ours", "txt_orig", "txt_ours", "odt_orig", "odt_ours", "odt_orig2", "txt_orig2", "stage"):
        shutil.rmtree(work / sub, ignore_errors=True)
        (work / sub).mkdir(parents=True)
    profile = work / "profile"

    names, failed_rso = {}, []
    for i, path in enumerate(docs):
        name = f"{i:03}"
        src = work / "orig" / f"{name}{Path(path).suffix}"
        shutil.copyfile(REPO / path, src)
        r = subprocess.run([args.rso, "convert", str(src), str(work / "ours" / f"{name}.odt")],
                           capture_output=True, text=True)
        if r.returncode == 0:
            names[name] = path
        else:
            failed_rso.append((path, r.stderr.strip().splitlines()[-1:] or ["?"]))

    # The office opens both versions from one path, stage/<name>.<original suffix>, because it
    # rewrites relative links in a document against the folder the file came from.
    stage = work / "stage"

    def staged(which, only=None):
        shutil.rmtree(stage, ignore_errors=True)
        stage.mkdir()
        out = []
        for orig in sorted((work / "orig").iterdir()):
            if only is not None and orig.stem not in only:
                continue
            src = orig if which == "orig" else work / "ours" / f"{orig.stem}.odt"
            if src.exists():
                shutil.copyfile(src, stage / orig.name)
                out.append(stage / orig.name)
        return out

    aoo = None
    if args.aoo:
        sys.path.insert(0, str(Path(__file__).parent))
        from run_oracle import Office
        aoo = Office(args.aoo, f"rso-open-{os.getpid()}")
        aoo.start()

    def convert(files, txt_dir, odt_dir):
        if aoo:
            aoo_convert(aoo, args.aoo, txt_dir, odt_dir, files)
            return
        if txt_dir:
            office_convert(args.office, profile, "txt:Text (encoded):UTF8", txt_dir, files)
        office_convert(args.office, profile, "odt", odt_dir, files)

    try:
        return check(args, work, names, failed_rso, staged, convert)
    finally:
        if aoo:
            aoo.stop()


def check(args, work, names, failed_rso, staged, convert) -> int:
    for which in ("orig", "ours"):
        convert(staged(which), work / f"txt_{which}", work / f"odt_{which}")

    problems, not_opened, noisy, checked = [], [], [], 0

    def report(path, found):
        for what, lines in found:
            problems.append(path)
            print(f"FAIL {path}: {what}")
            for line in lines[:args.show]:
                print("    " + line[:300])

    for name, path in sorted(names.items()):
        orig = next((work / "orig").glob(name + ".*"))
        ours_file = work / "ours" / f"{name}.odt"
        t_orig, t_ours = work / "txt_orig" / f"{name}.txt", work / "txt_ours" / f"{name}.txt"
        o_orig, o_ours = work / "odt_orig" / f"{name}.odt", work / "odt_ours" / f"{name}.odt"
        if not t_orig.exists() or not o_orig.exists():
            not_opened.append(path)
            continue
        checked += 1
        found = []
        if orig.suffix == ".odt" and (d := differences(orig, ours_file)):
            found.append((f"rso's file differs from the original in {len(d)} lines", d))
        if not t_ours.exists() or not o_ours.exists():
            found.append(("the office can't open rso's file", []))
        else:
            if t_orig.read_bytes() != t_ours.read_bytes():
                found.append(("the office reads different text", []))
            if d := differences(o_orig, o_ours, loose=True):
                noisy.append((name, path, found, d))
                continue
        report(path, found)

    # Where the office's saves differ, see what it changes between two saves of the original.
    if noisy:
        again = staged("orig", {n for n, *_ in noisy})
        convert(again, work / "txt_orig2", work / "odt_orig2")
    for name, path, found, d in noisy:
        o_orig2 = work / "odt_orig2" / f"{name}.odt"
        noise = ({line[1:] for line in differences(work / "odt_orig" / f"{name}.odt", o_orig2, loose=True)}
                 if o_orig2.exists() else set())
        left = [line for line in d if line[1:] not in noise]
        if left:
            found.append((f"the office saves it differently in {len(left)} lines", left))
        elif d:
            print(f"note {path}: the office's saves differ only as its own two saves of the original do")
        report(path, found)

    print(f"\n{checked} documents checked, {len(set(problems))} with problems.")
    if not_opened:
        print(f"The office can't open {len(not_opened)} originals, so they weren't checked:")
        for p in not_opened:
            print("    " + p)
    if failed_rso:
        print(f"rso couldn't convert {len(failed_rso)}:")
        for p, why in failed_rso:
            print(f"    {p}: {why[0]}")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
