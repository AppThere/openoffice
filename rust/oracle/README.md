<!--
 Licensed to the Apache Software Foundation (ASF) under one
 or more contributor license agreements.  See the NOTICE file
 distributed with this work for additional information
 regarding copyright ownership.  The ASF licenses this file
 to you under the Apache License, Version 2.0 (the
 "License"); you may not use this file except in compliance
 with the License.  You may obtain a copy of the License at

   http://www.apache.org/licenses/LICENSE-2.0

 Unless required by applicable law or agreed to in writing,
 software distributed under the License is distributed on an
 "AS IS" BASIS, WITHOUT WARRANTIES OR CONDITIONS OF ANY
 KIND, either express or implied.  See the License for the
 specific language governing permissions and limitations
 under the License.
-->

# The AOO oracle

Phase 0 of the plan compares the rewrite against Apache OpenOffice itself. This folder runs AOO
4.1.17, the last release, headless over the corpus and keeps what it produced as golden files.

- `tests/corpus.toml` lists the documents: every Writer, Calc, Impress and Draw file in AOO's own
  test folders, with its SHA-256 (`cargo xtask corpus` rebuilds it, `--check` is in CI).
- `run_oracle.py` starts AOO, and for each document runs `aoo_export.py` in AOO's own Python
  (2.7, through UNO). It keeps `text.txt` for text documents and `cells.json` for spreadsheets
  under `tests/golden/<document path>/`, gzipped (`.gz`) when over 512 KiB. The ODF round-trip and the PDF are written to a scratch
  folder and not committed; `compare_pages.py` checks our pages against those PDFs.
- `tests/golden/oracle.toml` records the AOO build, each document's hash and whether AOO
  converted it, with the reason when it didn't. The first run converted 244 of 256: AOO refuses
  the deliberately broken xmlsecurity documents and a few others, and two big performance-test
  sheets take over five minutes.
- `install_aoo.sh` downloads AOO from Apache's own servers, checks Apache's SHA-512 and unpacks
  it without installing anything system-wide.

## Running it

```sh
sh rust/oracle/install_aoo.sh /opt/aoo
python3 rust/oracle/run_oracle.py --aoo /opt/aoo/opt/openoffice4/program
python3 rust/oracle/run_oracle.py --aoo ... --only sw/qa   # a subset, oracle.toml untouched
```

Or in a container, with the fonts fixed: see the `Dockerfile`.

Volatile cells (`NOW()`, `RAND()` and the like) are marked `volatile` in `cells.json`, so a
comparison skips their values.

## Saved files open unchanged

`check_open_unchanged.py` round-trips every Writer document in the corpus through `rso convert`
and has an office suite (LibreOffice or AOO) open the original and the saved file. The office
must read the same text from both and save them the same way; our saved content must also match
the original. Comparisons ignore what an office makes up on every save, such as fresh `xml:id`
values, and anything the office changes between two saves of the original itself.

```sh
cargo build --release -p rso-cli
python3 rust/oracle/check_open_unchanged.py --office /usr/bin/soffice
python3 rust/oracle/check_open_unchanged.py --aoo /opt/aoo/opt/openoffice4/program
```

AOO's `-convert-to` never finishes when headless, so with `--aoo` the script drives AOO over
UNO through `aoo_export.py`, the same way `run_oracle.py` does.

On Dec 23, 2026 both passed: AOO 4.1.17 on all 73 corpus documents it opens, LibreOffice 24.2 on
all 69. `rso` refuses two corpus files that have no `content.xml` (CUSTOM.odt and
invalid_ooo2_x_macro5.odt) with an error, not a crash.

## Page images

`compare_pages.py` lays out every text document in the corpus that AOO exported to PDF, with
`rso convert`, and compares our PDF with AOO's: page count, page sizes, the first line of each
page, the shift of matching lines, and the share of pixels that differ at 50 dpi.

```sh
cargo build --release -p rso-cli
RSO_FONT_PATH=/opt/aoo/opt/openoffice4/share/fonts/truetype RSO_NO_SYSTEM_FONTS=1 \
  python3 rust/oracle/compare_pages.py --ref /tmp/rso-oracle --report pages.md
```

`--ref` is the scratch folder that `run_oracle.py` wrote the PDFs to. Point `RSO_FONT_PATH` at
AOO's own fonts so both lay out with the same ones. We still prefer the bundled Arimo, Tinos and
Cousine, which have the same metrics as Liberation Sans, Serif and Mono, so line positions read
from the PDF text differ by about half a point (the fonts' bounding boxes) where the pixels
agree. It needs `pdftotext` and `pdftoppm` (poppler) and Pillow.

On Dec 23, 2026, 67 of the 71 documents had AOO's page count. The four that don't are the two
copies of `CheckFlies.odt` (floating frames aren't laid out yet) and the two long performance
documents `plain_200p.odt` (236 pages to AOO's 237) and `complex_800p.odt` (872 to 860), which
lay out on the printer (`PrinterIndependentLayout` is `disabled`), whose glyph widths we only
approximate.

## Geometry outputs

AOO disables most of its own clipper tests because their expected strings went stale. The
ports in `rso-geom` check against what AOO 4.1.17's `libbasegfx` actually returns for the same
inputs, kept in `crates/rso-geom/tests/data/aoo-clipper.tsv`. `basegfx/build.sh` rebuilds that
file: it compiles `basegfx/harness.cxx` against the installed AOO and AOO's source headers.

```sh
sh rust/oracle/basegfx/build.sh <openoffice>/main /opt/aoo/opt/openoffice4/program \
    > rust/crates/rso-geom/tests/data/aoo-clipper.tsv
```
