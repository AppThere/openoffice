#!/usr/bin/env python3
"""Runs Apache OpenOffice headless over tests/corpus.toml and writes the golden files.

    python3 rust/oracle/run_oracle.py --aoo /opt/openoffice4/program

For each corpus document it keeps, under rust/tests/golden/<document path>/:
    text.txt     AOO's plain text export (text documents)
    cells.json   every non-empty cell with its formula, value and text (spreadsheets)
Files over 512 KiB are stored gzipped, as text.txt.gz or cells.json.gz.
The ODF round-trip and the PDF go to --scratch and are not committed, to keep the repository
small; page image goldens come with phase 2. rust/tests/golden/oracle.toml records the AOO
version, each document's hash and whether AOO converted it.
"""

import argparse
import gzip
import hashlib
import os
import shutil
import subprocess
import sys
import tempfile
import time
import tomllib
from pathlib import Path

RUST = Path(__file__).resolve().parent.parent
REPO = RUST.parent
KEPT = ("text.txt", "cells.json")
# Golden files larger than this are stored gzipped (name.gz), so the few huge performance-test
# sheets don't bloat the repository. The gzip header carries no name or time, so reruns are
# byte-identical.
GZIP_ABOVE = 512 * 1024


class Office:
    def __init__(self, program: Path, pipe: str):
        self.program, self.pipe, self.proc = program, pipe, None
        self.profile = tempfile.mkdtemp(prefix="aoo-profile-")

    def start(self):
        self.proc = subprocess.Popen(
            [str(self.program / "soffice"), "-headless", "-invisible", "-nologo", "-norestore",
             "-nofirststartwizard", "-nodefault",
             f"-env:UserInstallation={Path(self.profile).as_uri()}",
             f"-accept=pipe,name={self.pipe};urp;"],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
        time.sleep(5)

    def stop(self):
        if self.proc:
            subprocess.run(["pkill", "-9", "-f", f"name={self.pipe};urp"], check=False)
            self.proc.wait(timeout=30)
            self.proc = None

    def restart(self):
        self.stop()
        self.start()


def aoo_version(program: Path) -> str:
    keys = dict(l.split("=", 1) for l in (program / "versionrc").read_text(errors="replace").splitlines() if "=" in l)
    return f"Apache OpenOffice {keys.get('OOOPackageVersion', '?')} ({keys.get('buildid', '?')}, {keys.get('Revision', '?')})"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--aoo", required=True, type=Path, help="AOO's program/ directory")
    ap.add_argument("--golden", type=Path, default=RUST / "tests" / "golden")
    ap.add_argument("--scratch", type=Path, default=Path(tempfile.gettempdir()) / "rso-oracle")
    ap.add_argument("--timeout", type=int, default=120, help="seconds per document")
    ap.add_argument("--only", action="append", default=[],
                    help="convert only documents whose path contains this (repeatable)")
    ap.add_argument("--kind", choices=("text", "sheet", "presentation", "drawing"),
                    help="convert only documents of this kind")
    args = ap.parse_args()

    corpus = tomllib.loads((RUST / "tests" / "corpus.toml").read_text())["doc"]
    everything = {d["path"] for d in corpus}
    if args.only:
        corpus = [d for d in corpus if any(o in d["path"] for o in args.only)]
    if args.kind:
        corpus = [d for d in corpus if d["kind"] == args.kind]
    office = Office(args.aoo, f"rso-oracle-{os.getpid()}")
    office.start()
    results = []
    try:
        for i, doc in enumerate(corpus, 1):
            src = REPO / doc["path"]
            data = src.read_bytes()
            if hashlib.sha256(data).hexdigest() != doc["sha256"]:
                sys.exit(f"{doc['path']}: hash differs from corpus.toml; run `cargo xtask corpus`")
            out = args.scratch / doc["path"]
            shutil.rmtree(out, ignore_errors=True)
            out.mkdir(parents=True)
            try:
                run = subprocess.run(
                    [str(args.aoo / "python"), str(Path(__file__).parent / "aoo_export.py"),
                     office.pipe, str(src), doc["kind"], str(out)],
                    capture_output=True, text=True, timeout=args.timeout)
                status = "ok" if run.returncode == 0 else "failed"
                reason = run.stderr.strip().splitlines()[-1] if run.returncode else ""
            except subprocess.TimeoutExpired:
                status, reason = "failed", f"timed out after {args.timeout}s"
            if status != "ok":
                office.restart()
                # Keep the goldens of an earlier good run: a timeout or crash can leave a
                # partial or empty file in the scratch folder, which must not replace them.
                golden = args.golden / doc["path"]
                kept = sorted(p.name for p in golden.iterdir()) if golden.is_dir() else []
                results.append((doc, status, reason, kept))
                print(f"[{i}/{len(corpus)}] {status:6} {doc['path']} {reason}", flush=True)
                continue
            golden = args.golden / doc["path"]
            shutil.rmtree(golden, ignore_errors=True)
            kept = []
            for name in KEPT:
                if (out / name).exists():
                    golden.mkdir(parents=True, exist_ok=True)
                    data = (out / name).read_bytes()
                    if len(data) > GZIP_ABOVE:
                        name += ".gz"
                        data = gzip.compress(data, compresslevel=9, mtime=0)
                    (golden / name).write_bytes(data)
                    kept.append(name)
            results.append((doc, status, reason, kept))
            print(f"[{i}/{len(corpus)}] {status:6} {doc['path']} {reason}", flush=True)
    finally:
        office.stop()

    # Merge with the earlier record, so a partial run keeps the other documents' entries.
    record = args.golden / "oracle.toml"
    entries = {}
    if record.exists():
        entries = {d["path"]: d for d in tomllib.loads(record.read_text()).get("doc", [])}
    for doc, status, reason, kept in results:
        entries[doc["path"]] = {"path": doc["path"], "sha256": doc["sha256"], "status": status,
                                "golden": kept, "reason": reason}
    lines = [
        "# Written by rust/oracle/run_oracle.py. Each document's golden files sit in a folder",
        "# named after its path. A changed sha256 means the goldens are stale.",
        "",
        f'aoo = "{aoo_version(args.aoo)}"',
        "",
    ]
    for path in sorted(p for p in entries if p in everything):
        e = entries[path]
        lines += ["[[doc]]", f'path = "{e["path"]}"', f'sha256 = "{e["sha256"]}"',
                  f'status = "{e["status"]}"']
        if e.get("golden"):
            lines.append("golden = [" + ", ".join(f'"{k}"' for k in e["golden"]) + "]")
        if e.get("reason"):
            lines.append("reason = " + json_str(e["reason"]))
        lines.append("")
    args.golden.mkdir(parents=True, exist_ok=True)
    record.write_text("\n".join(lines))
    ok = sum(1 for r in results if r[1] == "ok")
    print(f"{ok} of {len(results)} documents converted")


def json_str(s: str) -> str:
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'


if __name__ == "__main__":
    main()
