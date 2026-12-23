import RsoFfi
import RsoShell
import SwiftUI

/// What every window shows over the pages: forms, the save question, reports and messages.
struct Dialogs: ViewModifier {
    @ObservedObject var model: WriterModel

    func body(content: Content) -> some View {
        content
            .sheet(item: formBinding) { form in
                FormSheet(form: form.spec, values: form.values) { model.answer($0) }
                    .interactiveDismissDisabled()
            }
            .sheet(item: reportBinding) { report in
                ReportSheet(title: report.title, text: report.text) { model.dismissReport() }
            }
            .alert(saveTitle, isPresented: askingToSave) {
                Button("Save") { model.answer(.save) }
                Button("Don't Save", role: .destructive) { model.answer(.discard) }
                Button("Cancel", role: .cancel) { model.answer(.cancel) }
            } message: {
                Text("Your changes will be lost if you don't save them.")
            }
            .alert("AppThere Writer", isPresented: showingAbout) {
                Button("OK") { model.dismissReport() }
            } message: {
                Text("Version \(version())\nA Rust rewrite of Apache OpenOffice Writer.")
            }
            .alert(model.message ?? "", isPresented: showingMessage) {
                Button("OK") { model.message = nil }
            }
    }

    struct PendingForm: Identifiable {
        let spec: FormSpec
        let values: [FieldValue]
        var id: String { spec.id }
    }

    struct PendingReport: Identifiable {
        let title: String
        let text: String
        var id: String { title }
    }

    private var formBinding: Binding<PendingForm?> {
        Binding(get: {
            if case let .form(f, v, _) = model.pending { return PendingForm(spec: f, values: v) }
            return nil
        }, set: { if $0 == nil, case .form = model.pending { model.answer(nil as [FieldValue]?) } })
    }

    private var reportBinding: Binding<PendingReport?> {
        Binding(get: {
            if case let .report(t, x, _) = model.pending { return PendingReport(title: t, text: x) }
            return nil
        }, set: { if $0 == nil, case .report = model.pending { model.dismissReport() } })
    }

    private var saveTitle: String {
        if case let .askToSave(t, _) = model.pending { return "Save changes to “\(t)”?" }
        return ""
    }

    private var askingToSave: Binding<Bool> {
        Binding(get: { if case .askToSave = model.pending { return true }; return false },
                set: { if !$0, case .askToSave = model.pending { model.answer(.cancel) } })
    }

    private var showingAbout: Binding<Bool> {
        Binding(get: { if case .about = model.pending { return true }; return false },
                set: { if !$0, case .about = model.pending { model.dismissReport() } })
    }

    private var showingMessage: Binding<Bool> {
        Binding(get: { model.message != nil }, set: { if !$0 { model.message = nil } })
    }
}

struct ReportSheet: View {
    let title: String
    let text: String
    let done: () -> Void

    var body: some View {
        NavigationStack {
            ScrollView { Text(text).textSelection(.enabled).frame(maxWidth: .infinity, alignment: .leading).padding() }
                .navigationTitle(title)
                .toolbar { ToolbarItem(placement: .confirmationAction) { Button("Done", action: done) } }
        }
        #if os(macOS)
        .frame(minWidth: 360, minHeight: 240)
        #endif
    }
}

extension View {
    public func writerDialogs(_ model: WriterModel) -> some View { modifier(Dialogs(model: model)) }
}

#if os(macOS)
/// A Mac window: the desktop toolbars, the pages and the status bar, as in the GTK app.
public struct MacWriterView: View {
    @ObservedObject var model: WriterModel
    private let bars = toolbars()

    public init(model: WriterModel) { self.model = model }

    public var body: some View {
        VStack(spacing: 0) {
            if !model.fullScreen {
                ForEach(Array(bars.enumerated()), id: \.offset) { _, bar in
                    ToolRow(tools: bar.tools, state: model.state, invoke: model.invoke) { kind, value in
                        model.session.setBox(kind, value)
                    }
                    Divider()
                }
            }
            DocumentCanvas(model: model)
            if model.statusBar {
                Divider()
                StatusLine(status: model.state.status)
            }
        }
        .navigationTitle(StatusText.title(model.state.status))
        .navigationSubtitle(model.state.status.folder)
        .writerDialogs(model)
        .frame(minWidth: 600, minHeight: 400)
    }
}

/// The app's menus, from the same menu model as the other shells, acting on the front window.
public struct WriterCommands: Commands {
    @FocusedObject private var model: WriterModel?
    private let menus = menubar()

    public init() {}

    public var body: some Commands {
        CommandGroup(replacing: .newItem) { menu("File") }
        CommandGroup(replacing: .undoRedo) {}
        CommandGroup(replacing: .pasteboard) { menu("Edit") }
        CommandGroup(after: .toolbar) { menu("View") }
        CommandGroup(replacing: .help) { menu("Help") }
        CommandMenu("Insert") { menu("Insert") }
        CommandMenu("Format") { menu("Format") }
        CommandMenu("Table") { menu("Table") }
        CommandMenu("Tools") { menu("Tools") }
    }

    @ViewBuilder
    private func menu(_ name: String) -> some View {
        if let m = menus.first(where: { $0.plainLabel == name }) {
            MenuItems(nodes: MenuTree.build(m), state: model?.state ?? ShellState(),
                      invoke: { model?.invoke($0) }, shortcuts: true)
                .disabled(model == nil)
        }
    }
}
#endif

#if os(iOS)
/// An iPhone or iPad window. It opens for reading; Edit brings the keyboard and the compact
/// formatting bar above it. The menus sit behind one button, as nested menus.
public struct TouchWriterView: View {
    @ObservedObject var model: WriterModel
    @Environment(\.horizontalSizeClass) private var width
    private let menus = menubar()
    private let bars = toolbars()

    public init(model: WriterModel) { self.model = model }

    public var body: some View {
        NavigationStack {
            VStack(spacing: 0) {
                if model.editing, width == .regular, !model.fullScreen, let format = bars.last {
                    // An iPad has room for the formatting toolbar above the pages.
                    ToolRow(tools: format.tools, state: model.state, invoke: model.invoke) { kind, value in
                        model.session.setBox(kind, value)
                    }
                    Divider()
                }
                DocumentCanvas(model: model).ignoresSafeArea(.container, edges: .bottom)
                if model.statusBar, !model.editing {
                    StatusLine(status: model.state.status).background(.bar)
                }
            }
            .navigationTitle(StatusText.title(model.state.status))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarLeading) {
                    Menu {
                        ForEach(Array(menus.enumerated()), id: \.offset) { _, m in
                            Menu(m.plainLabel) {
                                MenuItems(nodes: MenuTree.build(m), state: model.state, invoke: model.invoke)
                            }
                        }
                    } label: {
                        Image(systemName: "line.3.horizontal")
                    }
                    .accessibilityLabel("Menu")
                    .accessibilityIdentifier("menu")
                }
                ToolbarItem(placement: .topBarTrailing) {
                    Button(model.editing ? "Done" : "Edit") { model.editing.toggle() }
                        .accessibilityIdentifier("edit")
                }
            }
        }
        .writerDialogs(model)
        .fileImporter(isPresented: $model.picking, allowedContentTypes: WriterModel.openable) { result in
            if case let .success(url) = result { model.open(url) }
        }
        .fileMover(isPresented: exporting, file: model.exporting) { result in
            model.exported(to: try? result.get())
        }
    }

    private var exporting: Binding<Bool> {
        Binding(get: { model.exporting != nil }, set: { if !$0 { model.exported(to: nil) } })
    }
}
#endif
