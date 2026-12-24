import Foundation
import RsoFfi
@testable import RsoShell
import XCTest

final class KeysTests: XCTestCase {
    func testNames() {
        XCTAssertEqual(Keys.macName(keyCode: 123), "Left")
        XCTAssertEqual(Keys.macName(keyCode: 51), "Backspace")
        XCTAssertEqual(Keys.macName(keyCode: 98), "F7")
        XCTAssertEqual(Keys.hidName(usage: 0x50), "Left")
        XCTAssertEqual(Keys.hidName(usage: 0x3D), "F4")
        XCTAssertEqual(Keys.characterName("B"), "b")
        XCTAssertEqual(Keys.characterName("="), "+")
        XCTAssertNil(Keys.characterName("ab"))
    }

    func testPlainCharactersAreLeftToTheInputMethod() {
        XCTAssertNil(Keys.forDocument(name: "a", command: false, shift: true, option: false))
        XCTAssertEqual(Keys.forDocument(name: "b", command: true, shift: false, option: false),
                       KeyEvent(name: "b", ctrl: true, shift: false, alt: false))
        XCTAssertEqual(Keys.forDocument(name: "Left", command: false, shift: true, option: false)?.shift, true)
        XCTAssertNil(Keys.forDocument(name: "e", command: false, shift: false, option: true), "Option+E starts an accent")
        XCTAssertEqual(Keys.forDocument(name: "Left", command: false, shift: false, option: true)?.alt, true)
    }

    func testShortcutsShowAsOnAMac() {
        XCTAssertEqual(Keys.display("Ctrl+Shift+S"), "⇧⌘S")
        XCTAssertEqual(Keys.display("Ctrl+plus"), "⌘+")
        XCTAssertEqual(Keys.display("Ctrl+Alt+Left"), "⌥⌘←")
    }

    func testCommandOAsksTheAppToOpen() {
        let d = Document.newText()
        XCTAssertEqual(d.key(key: Keys.forDocument(name: "o", command: true, shift: false, option: false)!), .invoke(command: "app.open"))
    }
}

final class MenuAndStatusTests: XCTestCase {
    func testFlatEntriesNestBackIntoSubmenus() {
        let menus = menubar()
        XCTAssertEqual(menus.first?.plainLabel, "File")
        for m in menus { XCTAssertEqual(MenuTree.count(MenuTree.build(m)), m.entries.count) }
        let sub = menus.flatMap { MenuTree.build($0) }.first { $0.entry.kind == .submenu }!
        XCTAssertFalse(sub.children.isEmpty)
        XCTAssertTrue(sub.children.allSatisfy { $0.entry.depth == sub.entry.depth + 1 })
    }

    func testTheMobileBarStartsWithUndoAndHasBold() {
        let commands = mobileToolbar().tools.compactMap { t -> String? in
            if case let .button(item) = t { return item.command }
            return nil
        }
        XCTAssertEqual(commands.first, "writer.edit.undo")
        XCTAssertTrue(commands.contains("writer.format.bold"))
    }

    func testStatusTexts() {
        var s = Status(title: "Letter.odt", folder: "/k", modified: true, page: 2, pages: 5, words: 120, characters: 640, zoomPercent: 150)
        XCTAssertEqual(StatusText.title(s), "• Letter.odt")
        XCTAssertEqual(StatusText.page(s), "Page 2 of 5")
        XCTAssertEqual(StatusText.words(s), "120 words, 640 characters")
        s.words = 1
        s.characters = 1
        XCTAssertEqual(StatusText.words(s), "1 word, 1 character")
        XCTAssertEqual(StatusText.zoom(s), "150%")
    }

    func testFormValues() {
        XCTAssertEqual(FormValues.colorText(.number(value: Double(0xFF8000))), "#FF8000")
        XCTAssertEqual(FormValues.parseColor("#00ff00"), .number(value: Double(0x00FF00)))
        XCTAssertEqual(FormValues.parseColor(" "), .empty)
        XCTAssertNil(FormValues.parseColor("green"))
        let o = [ChoiceOption(value: 0, label: "Left"), ChoiceOption(value: 3, label: "Centre")]
        XCTAssertEqual(FormValues.choiceIndex(o, .number(value: 3)), 1)
        XCTAssertEqual(FormValues.parseNumber("2,6", integer: true), .number(value: 3))
        XCTAssertNil(FormValues.parseNumber("x", integer: false))
    }
}

/// The session carries out what the document asks of the shell; the host stands in for SwiftUI.
@MainActor
final class WriterSessionTests: XCTestCase {
    final class FakeHost: ShellHost {
        var form: (FormSpec, [FieldValue]) -> [FieldValue]? = { _, v in v }
        var savePath: (String, Bool) -> String? = { _, _ in nil }
        var ask: (String) -> SaveChoice = { _ in .cancel }
        var messages: [String] = []
        var reports: [(String, String)] = []
        var commands: [String] = []
        var forms: [FormSpec] = []
        var refreshes = 0

        func showForm(_ form: FormSpec, values: [FieldValue]) async -> [FieldValue]? {
            forms.append(form)
            return self.form(form, values)
        }
        func askSavePath(suggestedName: String, pdf: Bool) async -> String? { savePath(suggestedName, pdf) }
        func askToSave(title: String) async -> SaveChoice { ask(title) }
        func showReport(title: String, text: String) async { reports.append((title, text)) }
        func runWindowCommand(_ command: String) { commands.append(command) }
        func showMessage(_ text: String) { messages.append(text) }
        func refresh(_ state: ShellState) { refreshes += 1 }
    }

    func testTypingRefreshesTheState() async {
        let host = FakeHost()
        let s = WriterSession(document: .newText(), host: host)
        s.commit("Hello world")
        XCTAssertGreaterThan(host.refreshes, 0)
        XCTAssertEqual(s.state.status.words, 2)
        await s.invoke("writer.format.bold")
        XCTAssertTrue(s.state.isChecked("writer.format.bold"))
    }

    func testAFormCommandAsksAndRuns() async {
        let host = FakeHost()
        host.form = { f, v in zip(f.fields, v).map { ["Columns", "Rows"].contains($0.name) ? .number(value: 2) : $1 } }
        let s = WriterSession(document: .newText(), host: host)
        let done = await s.invoke("writer.insert.table")
        XCTAssertTrue(done)
        XCTAssertEqual(host.forms.map(\.id), ["insert_table"])
        XCTAssertEqual(s.document.accessibleText().paragraphs.count, 5)
    }

    func testSaveAsksForAPathThenSaves() async throws {
        let path = FileManager.default.temporaryDirectory.appendingPathComponent("rso-shell-\(UUID()).odt").path
        let host = FakeHost()
        host.savePath = { _, pdf in pdf ? nil : path }
        let s = WriterSession(document: .newText(), host: host)
        s.commit("Saved")
        let saved = await s.invoke("writer.file.save")
        XCTAssertTrue(saved)
        XCTAssertFalse(s.state.status.modified)
        XCTAssertEqual(try Document.open(path: path).accessibleText().text, "Saved\n")
        try? FileManager.default.removeItem(atPath: path)
    }

    func testReportsWindowCommandsAndMessages() async {
        let host = FakeHost()
        let s = WriterSession(document: .newText(), host: host)
        s.commit("one two three")
        await s.invoke("writer.tools.word_count")
        XCTAssertTrue(host.reports.first?.1.contains("Words: 3") == true)
        await s.invoke("app.open")
        XCTAssertEqual(host.commands, ["app.open"])
        s.setBox(.fontSize, "huge")
        XCTAssertEqual(host.messages.count, 1)
        XCTAssertFalse(host.messages[0].contains("Invalid("))
        s.setBox(.fontSize, "18")
        XCTAssertEqual(s.state.boxes?.size, 18)
    }

    func testClosingAChangedDocumentAsksFirst() async {
        let host = FakeHost()
        let s = WriterSession(document: .newText(), host: host)
        var closes = await s.canClose()
        XCTAssertTrue(closes)
        s.commit("x")
        closes = await s.canClose()
        XCTAssertFalse(closes)
        host.ask = { _ in .discard }
        closes = await s.canClose()
        XCTAssertTrue(closes)
        s.close()
        s.close()
        XCTAssertTrue(s.isClosed)
    }
}
