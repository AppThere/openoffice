import RsoFfi

/// What the screen shows of the document: every command's state, the style and font boxes and
/// the status. The document sends only what changed, so this keeps the rest.
public struct ShellState: Equatable {
    public var commands: [String: CommandState] = [:]
    public var boxes: BoxValues?
    public var status = Status(title: "", folder: "", modified: false, page: 1, pages: 1, words: 0, characters: 0, zoomPercent: 100)
    public var generation: UInt64 = 0

    public init() {}

    public func applying(_ update: StateUpdate) -> ShellState {
        var s = self
        for c in update.commands { s.commands[c.command] = c }
        if let b = update.boxes { s.boxes = b }
        s.status = update.status
        s.generation = update.generation
        return s
    }

    /// Commands the document doesn't track, the window's own, are always enabled.
    public func isEnabled(_ id: String) -> Bool { commands[id]?.enabled ?? true }

    public func isChecked(_ id: String) -> Bool { commands[id]?.checked ?? false }
}
