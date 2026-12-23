import AppKit
import RsoWriterKit
import SwiftUI

@main
struct WriterMacApp: App {
    var body: some Scene {
        WindowGroup(id: "writer") { WriterWindow() }
            .commands { WriterCommands() }
    }
}

/// One window, one document. File > New opens another window; Close and Quit ask to save first.
struct WriterWindow: View {
    @StateObject private var model = WriterModel()
    @Environment(\.openWindow) private var openWindow

    var body: some View {
        MacWriterView(model: model)
            .focusedSceneObject(model)
            .onAppear {
                model.onWindowCommand = { command in
                    switch command {
                    case "app.new": openWindow(id: "writer")
                    case "app.close": NSApp.keyWindow?.close()
                    case "app.quit": NSApp.terminate(nil)
                    case "view.full_screen": NSApp.keyWindow?.toggleFullScreen(nil)
                    default: break
                    }
                }
            }
    }
}
