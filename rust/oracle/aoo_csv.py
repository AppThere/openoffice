# -*- coding: utf-8 -*-
# Runs inside Apache OpenOffice's bundled Python (2.7) and talks to a running soffice over a
# pipe. Saves each spreadsheet as CSV the way Calc's "Text CSV" filter does with the options
# below, and notes which sheet it saved (the filter writes the active sheet only).
# Usage: python aoo_csv.py PIPE LIST.json OUT.json
from __future__ import print_function

import io
import json
import os
import sys
import tempfile

import uno
from com.sun.star.beans import PropertyValue

# Comma, double quote, UTF-8, from row 1, no column info, default language, quote only where
# needed, detect special numbers, save cell contents as shown.
OPTIONS = "44,34,76,1,,0,false,true,true"


def props(**kw):
    out = []
    for k, v in kw.items():
        p = PropertyValue()
        p.Name = k
        p.Value = v
        out.append(p)
    return tuple(out)


def main():
    pipe, list_path, out_path = sys.argv[1:4]
    local = uno.getComponentContext()
    resolver = local.ServiceManager.createInstanceWithContext(
        "com.sun.star.bridge.UnoUrlResolver", local)
    ctx = resolver.resolve("uno:pipe,name=%s;urp;StarOffice.ComponentContext" % pipe)
    desktop = ctx.ServiceManager.createInstanceWithContext("com.sun.star.frame.Desktop", ctx)
    with io.open(list_path, encoding="utf-8") as f:
        docs = json.load(f)
    results = {}
    tmp = tempfile.mkdtemp()
    for path in docs:
        doc = desktop.loadComponentFromURL(uno.systemPathToFileUrl(os.path.abspath(path)),
                                           "_blank", 0, props(Hidden=True, ReadOnly=True))
        try:
            active = doc.CurrentController.ActiveSheet.Name
            target = os.path.join(tmp, "out.csv")
            doc.storeToURL(uno.systemPathToFileUrl(target),
                           props(FilterName="Text - txt - csv (StarCalc)", FilterOptions=OPTIONS))
            with io.open(target, "rb") as f:
                data = f.read()
            results[path] = {"sheet": active, "csv": data.decode("utf-8")}
        finally:
            doc.close(True)
        print(path, file=sys.stderr)
    with io.open(out_path, "w", encoding="utf-8") as f:
        f.write(json.dumps(results, ensure_ascii=False, indent=1, sort_keys=True))


main()
