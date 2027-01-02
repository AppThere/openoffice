import XCTest

/// Drives the iPhone and iPad app as a person would, matching the Android app's screen tests.
final class WriterTouchUITests: XCTestCase {
    private var app: XCUIApplication!

    override func setUp() {
        continueAfterFailure = false
        app = XCUIApplication()
        app.launch()
    }

    private var document: XCUIElement { app.descendants(matching: .any)["document"] }

    private func text(_ id: String) -> String {
        let t = app.staticTexts[id]
        XCTAssertTrue(t.waitForExistence(timeout: 5))
        return t.label
    }

    /// Taps the middle of an element. In this app the navigation bar's buttons and the
    /// keyboard's keys refuse XCTest's scroll-to-visible step, so a plain tap() fails on them.
    private func press(_ element: XCUIElement) {
        XCTAssertTrue(element.waitForExistence(timeout: 5))
        element.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5)).tap()
    }

    /// Types on the on-screen keyboard, key by key. The pages draw their own text, so XCTest
    /// doesn't see them as a focused text field and its typeText() refuses them.
    private func typeOnKeyboard(_ text: String) {
        let keys = app.keyboards.firstMatch
        // The first keyboard on a fresh simulator can carry an introduction that takes the taps.
        let intro = app.buttons["Continue"]
        if intro.waitForExistence(timeout: 2) { press(intro) }
        for ch in text {
            let name = ch == " " ? "space" : String(ch)
            var key = keys.keys[name]
            if !key.exists { key = keys.keys[name.uppercased()] }
            if !key.exists { key = keys.keys[name.lowercased()] }
            XCTAssertTrue(key.waitForExistence(timeout: 2), "no key for \(name)")
            press(key)
        }
    }

    /// The Intel simulator in CI can take many seconds to settle after a tap.
    private func wait(_ element: XCUIElement, _ format: String) {
        expectation(for: NSPredicate(format: format), evaluatedWith: element)
        waitForExpectations(timeout: 20)
    }

    func testOpensReadingWithTheStatusLine() {
        XCTAssertTrue(document.waitForExistence(timeout: 10))
        XCTAssertEqual(text("status-page"), "Page 1 of 1")
        XCTAssertFalse(app.descendants(matching: .any)["formatting-bar"].exists)
        XCTAssertFalse(app.keyboards.firstMatch.exists, "reading comes first")
    }

    func testEditingShowsTheFormattingBarAndTypingCounts() {
        press(app.buttons["edit"])
        XCTAssertTrue(app.keyboards.firstMatch.waitForExistence(timeout: 30))
        let bold = app.buttons["tool-writer.format.bold"]
        XCTAssertTrue(bold.waitForExistence(timeout: 10), "the formatting bar sits above the keyboard")
        typeOnKeyboard("Hello world")
        let typed = NSPredicate(format: "value CONTAINS[c] 'hello world'")
        let arrived = XCTNSPredicateExpectation(predicate: typed, object: document)
        if XCTWaiter.wait(for: [arrived], timeout: 20) != .completed {
            print("What the test saw on screen:\n\(app.debugDescription)")
            XCTFail("the pages read \"\(document.value as? String ?? "nothing")\"")
        }

        press(bold)
        wait(bold, "selected == true")

        press(app.buttons["edit"])
        XCTAssertTrue(app.keyboards.firstMatch.waitForNonExistence(timeout: 20))
        XCTAssertEqual(text("status-words"), "2 words, 11 characters")
    }

    func testInsertTableFromTheMenuAsksForItsSize() {
        press(app.buttons["menu"])
        let insert = app.buttons["Insert"]
        XCTAssertTrue(insert.waitForExistence(timeout: 5))
        insert.tap()
        // Menu items may carry their identifier or only their label, depending on the iOS release.
        let table = app.buttons.matching(NSPredicate(
            format: "identifier == 'menu-writer.insert.table' OR label == 'Table...' OR label == 'Table…'")).firstMatch
        XCTAssertTrue(table.waitForExistence(timeout: 5))
        table.tap()
        let ok = app.buttons["form-ok"]
        XCTAssertTrue(ok.waitForExistence(timeout: 5))
        ok.tap()
        XCTAssertTrue(ok.waitForNonExistence(timeout: 5))
        wait(document, "value CONTAINS '\\n'")
    }
}
