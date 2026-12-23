"""Reads a running rso-writer window the way a screen reader does, over AT-SPI.

Usage: atspi_probe.py EXPECTED_TEXT_FILE
Exits non-zero with a message when something a screen reader needs is missing.
"""
import sys
import time

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi  # noqa: E402


def fail(msg):
    print("FAIL:", msg)
    sys.exit(1)


def walk(o, out):
    try:
        out.append((o.get_role_name(), o.get_name(), o))
        for i in range(o.get_child_count()):
            c = o.get_child_at_index(i)
            if c is not None:
                walk(c, out)
    except Exception:
        pass
    return out


def find_app():
    desk = Atspi.get_desktop(0)
    for _ in range(100):
        for i in range(desk.get_child_count()):
            a = desk.get_child_at_index(i)
            if a is not None and (a.get_name() or "") == "rso-writer":
                return a
        time.sleep(0.1)
    fail("rso-writer isn't on the accessibility bus")


def canvas(app):
    for _ in range(50):
        nodes = walk(app, [])
        docs = [o for r, n, o in nodes if n == "Document" and r == "text"]
        if docs:
            return docs[0], nodes
        time.sleep(0.1)
    fail("no text object named Document")


def text_of(o):
    n = Atspi.Text.get_character_count(o)
    return Atspi.Text.get_text(o, 0, n)


def main():
    expected = open(sys.argv[1], encoding="utf-8").read()
    app = find_app()
    doc, nodes = canvas(app)
    roles = {r for r, _, _ in nodes}
    # AT-SPI versions name the button role "push button" or "button".
    for want in (("frame",), ("menu bar",), ("push button", "button")):
        if not roles & set(want):
            fail(f"no {want[0]} in the window: {sorted(roles)}")
    got = text_of(doc)
    if got != expected:
        fail(f"document text {got!r}, expected {expected!r}")
    st = doc.get_state_set()
    if not st.contains(Atspi.StateType.MULTI_LINE):
        fail("the document isn't multi-line")
    for _ in range(50):
        if doc.get_state_set().contains(Atspi.StateType.FOCUSED):
            break
        time.sleep(0.1)
    else:
        fail("the document doesn't have the focus")
    if Atspi.Text.get_caret_offset(doc) != 0:
        fail("the caret doesn't start at 0")
    w = Atspi.Text.get_string_at_offset(doc, 2, Atspi.TextGranularity.WORD)
    first_word = expected.split()[0]
    if not w.content.startswith(first_word) or w.start_offset != 0:
        fail(f"word at 2 is {w.content!r} at {w.start_offset}")
    second = expected.index("\n") + 1
    line = Atspi.Text.get_string_at_offset(doc, second + 1, Atspi.TextGranularity.LINE)
    if line.start_offset != second:
        fail(f"the second line starts at {line.start_offset}, expected {second}")

    # Typing on the X keyboard goes through GTK's input method into the document, and the
    # screen reader sees the new text and caret.
    Atspi.generate_keyboard_event(0, "Hi ", Atspi.KeySynthType.STRING)
    for _ in range(50):
        if text_of(doc).startswith("Hi "):
            break
        time.sleep(0.1)
    got = text_of(doc)
    if not got.startswith("Hi " + expected[:5]):
        fail(f"typed text didn't arrive: {got!r}")
    if Atspi.Text.get_caret_offset(doc) != 3:
        fail(f"caret at {Atspi.Text.get_caret_offset(doc)} after typing, expected 3")
    print("ok")


main()
