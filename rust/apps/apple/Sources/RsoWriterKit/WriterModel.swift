import Foundation
import RsoFfi
import RsoShell
import SwiftUI
#if os(macOS)
import AppKit
#endif
import UniformTypeIdentifiers

/// A dialog the window shows; answering it resumes the session.
public enum Pending: Identifiable {
    case form(FormSpec, [FieldValue], CheckedContinuation<[FieldValue]?, Never>)
    case askToSave(String, CheckedContinuation<SaveChoice, Never>)
    case report(String, String, CheckedContinuation<Void, Never>)
    case about

    public var id: String {
        switch self {
        case let .form(f, _, _): return "form-\(f.id)"
        case .askToSave: return "ask-to-save"
        case let .report(t, _, _): return "report-\(t)"
        case .about: return "about"
        }
    }
}

/// One window's document, and the host its session asks for dialogs and files.
///
/// On iPhone and iPad documents come from the Files app as security-scoped URLs, so the
/// document is a copy in the app's temporary folder, written back after a save.
@MainActor
public final class WriterModel: ObservableObject, ShellHost {
    @Published public private(set) var session: WriterSession!
    @Published public private(set) var state = ShellState()
    @Published public var editing = false
    @Published public var fullScreen = false
    @Published public var statusBar = true
    @Published public var pending: Pending?
    @Published public var message: String?
    /// Set to show the Files picker (iOS); the Mac uses an open panel.
    @Published public var picking = false
    /// A saved copy waiting for the user to choose where it goes (iOS).
    @Published public var exporting: URL?
    /// Called to open another window or close this one; the app decides how.
    public var onWindowCommand: (String) -> Void = { _ in }

    private var source: URL?
    private var copy: URL?

    public init() {
        session = WriterSession(document: .newText(), host: self)
        state = session.state
    }

    public init(path: String) throws {
        let doc = try Document.open(path: path)
        session = WriterSession(document: doc, host: self)
        state = session.state
        source = URL(fileURLWithPath: path)
    }

    public func invoke(_ command: String) {
        Task {
            let done = await session.invoke(command)
            #if os(iOS)
            if done, command == "writer.file.save", exporting == nil { writeBack() }
            #endif
        }
    }

    private func replace(with document: Document) {
        session?.close()
        session = WriterSession(document: document, host: self)
        state = session.state
    }

    /// Opens a document: a file on the Mac, a picked URL on iPhone and iPad.
    public func open(_ url: URL) {
        Task {
            guard await session.canClose() else { return }
            do {
                #if os(iOS)
                let scoped = url.startAccessingSecurityScopedResource()
                defer { if scoped { url.stopAccessingSecurityScopedResource() } }
                let folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
                try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
                let local = folder.appendingPathComponent(url.lastPathComponent)
                try FileManager.default.copyItem(at: url, to: local)
                replace(with: try Document.open(path: local.path))
                copy = local
                #else
                replace(with: try Document.open(path: url.path))
                #endif
                source = url
                editing = false
            } catch {
                showMessage(WriterSession.describe(error))
            }
        }
    }

    #if os(iOS)
    private func writeBack() {
        guard let source, let copy else { return }
        let scoped = source.startAccessingSecurityScopedResource()
        defer { if scoped { source.stopAccessingSecurityScopedResource() } }
        do {
            let data = try Data(contentsOf: copy)
            try data.write(to: source, options: .atomic)
        } catch {
            showMessage("Couldn't write back to the original file: \(error.localizedDescription)")
        }
    }

    /// The Files app placed the exported copy (or the user cancelled).
    public func exported(to url: URL?) {
        if let url, url.pathExtension != "pdf" {
            source = url
        }
        exporting = nil
    }
    #endif

    public func canClose() async -> Bool { await session.canClose() }

    public func answer(_ values: [FieldValue]?) {
        guard case let .form(_, _, c) = pending else { return }
        pending = nil
        c.resume(returning: values)
    }

    public func answer(_ choice: SaveChoice) {
        guard case let .askToSave(_, c) = pending else { return }
        pending = nil
        c.resume(returning: choice)
    }

    public func dismissReport() {
        if case let .report(_, _, c) = pending {
            pending = nil
            c.resume()
        } else if case .about = pending {
            pending = nil
        }
    }

    // ----- ShellHost -----

    public func showForm(_ form: FormSpec, values: [FieldValue]) async -> [FieldValue]? {
        await withCheckedContinuation { pending = .form(form, values, $0) }
    }

    public func askSavePath(suggestedName: String, pdf: Bool) async -> String? {
        #if os(macOS)
        let panel = NSSavePanel()
        panel.nameFieldStringValue = suggestedName
        panel.allowedContentTypes = [pdf ? .pdf : UTType(filenameExtension: "odt") ?? .data]
        panel.canCreateDirectories = true
        guard panel.runModal() == .OK, let url = panel.url else { return nil }
        if !pdf { source = url }
        return url.path
        #else
        // Save to a copy here, then let the Files app put it where the user chooses.
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let local = folder.appendingPathComponent(suggestedName)
        if !pdf { copy = local }
        exporting = local
        return local.path
        #endif
    }

    public func askToSave(title: String) async -> SaveChoice {
        await withCheckedContinuation { pending = .askToSave(title, $0) }
    }

    public func showReport(title: String, text: String) async {
        await withCheckedContinuation { pending = .report(title, text, $0) }
    }

    public func runWindowCommand(_ command: String) {
        switch command {
        case "app.new":
            Task {
                #if os(macOS)
                onWindowCommand(command)
                #else
                if await session.canClose() {
                    replace(with: .newText())
                    source = nil
                    copy = nil
                }
                #endif
            }
        case "app.open":
            #if os(macOS)
            let panel = NSOpenPanel()
            panel.allowedContentTypes = Self.openable
            if panel.runModal() == .OK, let url = panel.url { open(url) }
            #else
            picking = true
            #endif
        case "app.close", "app.quit":
            Task { if await session.canClose() { onWindowCommand(command) } }
        case "app.about":
            pending = .about
        case "view.full_screen":
            fullScreen.toggle()
            onWindowCommand(command)
        case "view.status_bar":
            statusBar.toggle()
        default:
            showMessage("“\(command)” isn't available here yet")
        }
    }

    public func showMessage(_ text: String) {
        message = text
    }

    public func refresh(_ state: ShellState) {
        self.state = state
    }

    public static let openable: [UTType] = ["odt", "docx", "doc", "rtf", "txt"].compactMap { UTType(filenameExtension: $0) }
}
