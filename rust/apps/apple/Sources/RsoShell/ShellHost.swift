import RsoFfi

/// What the user chose when asked to save before closing.
public enum SaveChoice { case save, discard, cancel }

/// The screen's side of a session: its dialogs, panels and chrome, all on the main thread.
@MainActor
public protocol ShellHost: AnyObject {
    /// Shows a form filled with these values; the values entered, or nil when cancelled.
    func showForm(_ form: FormSpec, values: [FieldValue]) async -> [FieldValue]?
    /// Asks where to save; a path, or nil when cancelled.
    func askSavePath(suggestedName: String, pdf: Bool) async -> String?
    func askToSave(title: String) async -> SaveChoice
    func showReport(title: String, text: String) async
    /// A command for the app itself: new, open, close, about, full screen.
    func runWindowCommand(_ command: String)
    /// A short message that something failed.
    func showMessage(_ text: String)
    /// The document changed: update the bars, the status and the pages.
    func refresh(_ state: ShellState)
}
