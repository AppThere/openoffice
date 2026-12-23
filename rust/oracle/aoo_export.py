# -*- coding: utf-8 -*-
# Runs inside Apache OpenOffice's bundled Python (2.7) and talks to a running soffice over a
# pipe. Converts one document into golden files:
#   text documents   -> text.txt          (AOO's "Text (encoded)" export, UTF-8, LF)
#   spreadsheets     -> cells.json        (every non-empty cell: formula, value and text)
#   every document   -> roundtrip.<ext>   (saved again as ODF; not committed)
#                    -> document.pdf      (PDF export; not committed)
# Usage: python aoo_export.py PIPE_NAME INPUT KIND OUT_DIR [nopdf]
from __future__ import print_function

import io
import json
import os
import re
import sys

import uno
from com.sun.star.beans import PropertyValue


def props(**kw):
    out = []
    for k, v in kw.items():
        p = PropertyValue()
        p.Name = k
        p.Value = v
        out.append(p)
    return tuple(out)


def url(path):
    return uno.systemPathToFileUrl(os.path.abspath(path))


ODF = {"text": ("odt", "writer8"), "sheet": ("ods", "calc8"),
       "presentation": ("odp", "impress8"), "drawing": ("odg", "draw8")}
PDF = {"text": "writer_pdf_Export", "sheet": "calc_pdf_Export",
       "presentation": "impress_pdf_Export", "drawing": "draw_pdf_Export"}

# Results of these change from run to run, so tests compare their formulas, not their values.
VOLATILE = re.compile(r"\b(NOW|TODAY|RAND|RANDBETWEEN|INFO|CELL)\s*\(", re.I)


def column_name(col):
    name = ""
    col += 1
    while col:
        col, rem = divmod(col - 1, 26)
        name = chr(ord("A") + rem) + name
    return name


def sheet_cells(doc):
    # Reads each sheet's used area in two calls (formulas, then values) and asks per cell only for
    # what a bulk read can't give: the displayed text, and for formulas the type and error code.
    sheets = []
    for i in range(doc.Sheets.Count):
        sheet = doc.Sheets.getByIndex(i)
        cursor = sheet.createCursor()
        cursor.gotoEndOfUsedArea(False)
        last_col = cursor.RangeAddress.EndColumn
        last_row = cursor.RangeAddress.EndRow
        area = sheet.getCellRangeByPosition(0, 0, last_col, last_row)
        formulas = area.getFormulaArray()
        data = area.getDataArray()
        cells = []
        for row in range(last_row + 1):
            for col in range(last_col + 1):
                formula = formulas[row][col]
                datum = data[row][col]
                if formula == u"" and datum == u"":
                    continue
                cell = sheet.getCellByPosition(col, row)
                if formula.startswith(u"="):
                    kind = cell.Type.value.lower()  # EMPTY, VALUE, TEXT or FORMULA
                else:
                    kind = "text" if isinstance(datum, (str, type(u""))) else "value"
                entry = {"cell": column_name(col) + str(row + 1), "type": kind, "text": cell.String}
                if isinstance(datum, float) and kind in ("value", "formula"):
                    entry["value"] = repr(datum)
                if kind == "formula":
                    entry["formula"] = formula
                    entry["error"] = cell.getError()
                    if VOLATILE.search(formula):
                        entry["volatile"] = True
                cells.append(entry)
        sheets.append({"name": sheet.Name, "cells": cells})
    return sheets


def main():
    pipe, src, kind, out_dir = sys.argv[1:5]
    pdf = sys.argv[5:6] != ["nopdf"]
    local = uno.getComponentContext()
    resolver = local.ServiceManager.createInstanceWithContext(
        "com.sun.star.bridge.UnoUrlResolver", local)
    ctx = resolver.resolve("uno:pipe,name=%s;urp;StarOffice.ComponentContext" % pipe)
    desktop = ctx.ServiceManager.createInstanceWithContext("com.sun.star.frame.Desktop", ctx)
    doc = desktop.loadComponentFromURL(url(src), "_blank", 0,
                                       props(Hidden=True, ReadOnly=True, MacroExecutionMode=0))
    if doc is None:
        raise SystemExit("could not load")
    try:
        if kind == "text":
            doc.storeToURL(url(os.path.join(out_dir, "text.txt")),
                           props(FilterName="Text (encoded)", FilterOptions="UTF8,LF"))
        if kind == "sheet":
            with io.open(os.path.join(out_dir, "cells.json"), "w", encoding="utf-8") as f:
                f.write(json.dumps({"sheets": sheet_cells(doc)}, indent=1, sort_keys=True,
                                   ensure_ascii=False, separators=(",", ": ")))
                f.write(u"\n")
        ext, filt = ODF[kind]
        doc.storeToURL(url(os.path.join(out_dir, "roundtrip." + ext)), props(FilterName=filt))
        if pdf:
            doc.storeToURL(url(os.path.join(out_dir, "document.pdf")), props(FilterName=PDF[kind]))
    finally:
        doc.close(True)


if __name__ == "__main__":
    main()
