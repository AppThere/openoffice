# -*- coding: utf-8 -*-
# Runs inside Apache OpenOffice's bundled Python (2.7) and talks to a running soffice over a
# pipe. Shows how Calc displays numbers: for each case it puts a value (or typed input) in a cell
# of a new spreadsheet and records the text Calc shows.
#   {"code", "locale", "value"}  -> "text": the cell's text with that format code
#   {"code", "locale", "string"} -> "text": a text cell's text with that format code
#   {"input", "locale"}          -> "type", "value", "code": what Calc made of the typed input
#   {"detect", "locale", "code"?} -> "value", "type", "code", "changed": what the number
#                                   formatter reads in the text (IsNumberFormat), with the code's
#                                   format or the locale's General; "error" when it is text
# A code Calc rejects gets "error" instead of "text".
# Usage: python aoo_numfmt.py PIPE_NAME CASES_JSON OUT_JSON
from __future__ import print_function

import datetime
import io
import json
import sys

import uno
from com.sun.star.beans import PropertyValue
from com.sun.star.lang import Locale


def props(**kw):
    out = []
    for k, v in kw.items():
        p = PropertyValue()
        p.Name = k
        p.Value = v
        out.append(p)
    return tuple(out)


def locale(tag):
    parts = tag.split("-")
    return Locale(parts[0], parts[1] if len(parts) > 1 else "", "")


def main():
    pipe, cases_path, out_path = sys.argv[1:4]
    local = uno.getComponentContext()
    resolver = local.ServiceManager.createInstanceWithContext(
        "com.sun.star.bridge.UnoUrlResolver", local)
    ctx = resolver.resolve("uno:pipe,name=%s;urp;StarOffice.ComponentContext" % pipe)
    desktop = ctx.ServiceManager.createInstanceWithContext("com.sun.star.frame.Desktop", ctx)
    # AOO's number formatter keeps the calendar it last loaded, so a [~jewish] code can change
    # what the next format shows. Each group of cases gets a document of its own.
    state = {"group": None, "doc": None}
    keys = {}

    def open_doc(group):
        if state["group"] == group and state["doc"] is not None:
            return
        if state["doc"] is not None:
            state["doc"].close(True)
        state["doc"] = desktop.loadComponentFromURL(
            "private:factory/scalc", "_blank", 0, props(Hidden=True))
        state["formats"] = state["doc"].getNumberFormats()
        state["formatter"] = ctx.ServiceManager.createInstanceWithContext(
            "com.sun.star.util.NumberFormatter", ctx)
        state["formatter"].attachNumberFormatsSupplier(state["doc"])
        state["cell"] = state["doc"].getSheets().getByIndex(0).getCellByPosition(0, 0)
        state["group"] = group
        keys.clear()

    def key(code, loc):
        formats = state["formats"]
        k = (code, loc)
        if k not in keys:
            l = locale(loc)
            n = formats.queryKey(code, l, False)
            if n == -1:
                # As PutEntry does: a code that scans to an existing one is that format.
                n = formats.queryKey(code, l, True)
            if n == -1:
                n = formats.addNew(code, l)
            keys[k] = n
        return keys[k]

    with io.open(cases_path, encoding="utf-8") as f:
        cases = json.load(f)
    out = []
    for c in cases:
        r = dict(c)
        open_doc(c.get("group"))
        formats, cell = state["formats"], state["cell"]
        try:
            if "detect" in c:
                l = locale(c["locale"])
                if "code" in c:
                    k = key(c["code"], c["locale"])
                else:
                    k = formats.getStandardFormat(16, l)  # NumberFormat.NUMBER: General
                nf = state["formatter"]
                n = nf.detectNumberFormat(k, c["detect"])
                r["value"] = nf.convertStringToNumber(k, c["detect"])
                f = formats.getByKey(n)
                r["type"] = f.getPropertyValue("Type")
                r["changed"] = n != k
                if n != k:
                    r["new_code"] = f.getPropertyValue("FormatString")
            elif "input" in c:
                cell.setPropertyValue("NumberFormat", 0)
                cell.setPropertyValue("CharLocale", locale(c["locale"]))
                cell.setFormula(c["input"])
                t = cell.getType().value
                r["type"] = {"VALUE": "value", "TEXT": "text", "FORMULA": "formula",
                             "EMPTY": "empty"}[t]
                if t == "VALUE":
                    r["value"] = cell.getValue()
                n = cell.getPropertyValue("NumberFormat")
                r["code"] = formats.getByKey(n).getPropertyValue("FormatString")
            else:
                cell.setPropertyValue("NumberFormat", key(c["code"], c["locale"]))
                if "string" in c:
                    cell.setString(c["string"])
                else:
                    cell.setValue(c["value"])
                r["text"] = cell.getString()
                r["aoo_code"] = formats.getByKey(key(c["code"], c["locale"])).getPropertyValue(
                    "FormatString")
        except Exception as e:
            r["error"] = type(e).__name__
        out.append(r)
    if state["doc"] is not None:
        state["doc"].close(True)
    with open(out_path, "wb") as f:
        f.write(json.dumps({"today": datetime.date.today().isoformat(), "cases": out}))


main()
