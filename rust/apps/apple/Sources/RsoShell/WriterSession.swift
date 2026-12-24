import Foundation
import RsoFfi

/// One document on one screen: carries out what the document asks of the shell (forms, save
/// paths, reports, app commands) through the host, as the GTK window's `invoke` does.
@MainActor
public final class WriterSession {
    public let document: Document
    public private(set) var state: ShellState
    /// Whether `close` has run; views check it, since a platform can call in after closing.
    public private(set) var isClosed = false
    private weak var host: ShellHost?
    private let listener: Listener

    public init(document: Document, host: ShellHost) {
        self.document = document
        self.host = host
        state = ShellState().applying(document.state())
        listener = Listener()
        listener.session = self
        document.setListener(listener: listener)
    }

    private final class Listener: DocumentListener, @unchecked Sendable {
        weak var session: WriterSession?
        func changed(update: StateUpdate) {
            // The document calls back on the thread that changed it: the main one, here.
            if Thread.isMainThread {
                MainActor.assumeIsolated { session?.apply(update) }
            } else {
                DispatchQueue.main.async { MainActor.assumeIsolated { self.session?.apply(update) } }
            }
        }
    }

    private func apply(_ update: StateUpdate) {
        state = state.applying(update)
        host?.refresh(state)
    }

    /// Runs a menu item or button's command; false when cancelled or failed.
    @discardableResult
    public func invoke(_ command: String) async -> Bool {
        await carryOut(document.invoke(command: command))
    }

    public func key(_ key: KeyEvent) -> Outcome { document.key(key: key) }

    @discardableResult
    public func commit(_ text: String) -> Outcome { document.commit(text: text) }

    public func setBox(_ kind: BoxKind, _ value: String) {
        do { try document.setBox(kind: kind, value: value) } catch { host?.showMessage(Self.describe(error)) }
    }

    private func carryOut(_ action: ShellAction) async -> Bool {
        guard let host else { return false }
        switch action {
        case .done:
            return true
        case let .showForm(form, values):
            guard let entered = await host.showForm(form, values: values) else { return false }
            do {
                return await carryOut(try document.submitForm(form: form.id, values: entered))
            } catch {
                host.showMessage(Self.describe(error))
                return false
            }
        case let .askSavePath(command, param, pdf, suggestedName):
            guard let path = await host.askSavePath(suggestedName: suggestedName, pdf: pdf) else { return false }
            do {
                try document.saveTo(command: command, param: param, path: path)
                return true
            } catch {
                host.showMessage(Self.describe(error))
                return false
            }
        case let .report(title, text):
            await host.showReport(title: title, text: text)
            return true
        case let .window(command):
            host.runWindowCommand(command)
            return true
        case let .failed(message):
            host.showMessage(message)
            return false
        }
    }

    /// Whether the document may close: asks to save a changed one first.
    public func canClose() async -> Bool {
        let status = document.status()
        guard status.modified, let host else { return true }
        switch await host.askToSave(title: status.title) {
        case .discard: return true
        case .save: return await invoke("writer.file.save") && !document.status().modified
        case .cancel: return false
        }
    }

    public func close() {
        guard !isClosed else { return }
        isClosed = true
        document.setListener(listener: nil)
    }

    /// The text of a failed call, without the binding's case name around it.
    public nonisolated static func describe(_ error: Error) -> String {
        if error is RsoError, let value = Mirror(reflecting: error).children.first?.value {
            if let s = value as? String { return s }
            if let s = Mirror(reflecting: value).children.first?.value as? String { return s }
        }
        return (error as? LocalizedError)?.errorDescription ?? "\(error)"
    }
}
