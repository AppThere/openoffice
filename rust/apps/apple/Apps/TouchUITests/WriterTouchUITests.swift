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
    private func text(_ id: String) -> String { app.staticTexts[id].label }

    private func wait(_ element: XCUIElement, _ format: String) {
        expectation(for: NSPredicate(format: format), evaluatedWith: element)
        waitForExpectations(timeout: 5)
    }

    func testOpensReadingWithTheStatusLine() {
        XCTAssertTrue(document.waitForExistence(timeout: 10))
        XCTAssertEqual(text("status-page"), "Page 1 of 1")
        XCTAssertFalse(app.descendants(matching: .any)["formatting-bar"].exists)
        XCTAssertFalse(app.keyboards.firstMatch.exists, "reading comes first")
    }

    func testEditingShowsTheFormattingBarAndTypingCounts() {
        app.buttons["edit"].tap()
        XCTAssertTrue(app.keyboards.firstMatch.waitForExistence(timeout: 5))
        let bold = app.buttons["tool-writer.format.bold"]
        XCTAssertTrue(bold.waitForExistence(timeout: 5), "the formatting bar sits above the keyboard")
        document.typeText("Hello world")
        wait(document, "value CONTAINS 'Hello world'")

        bold.tap()
        wait(bold, "selected == true")

        app.buttons["edit"].tap()
        XCTAssertFalse(app.keyboards.firstMatch.exists)
        XCTAssertEqual(text("status-words"), "2 words, 11 characters")
    }

    func testInsertTableFromTheMenuAsksForItsSize() {
        app.buttons["menu"].tap()
        app.buttons["Insert"].tap()
        app.buttons["menu-writer.insert.table"].firstMatch.tap()
        let ok = app.buttons["form-ok"]
        XCTAssertTrue(ok.waitForExistence(timeout: 5))
        ok.tap()
        XCTAssertTrue(ok.waitForNonExistence(timeout: 5))
        wait(document, "value CONTAINS '\\n'")
    }
}
