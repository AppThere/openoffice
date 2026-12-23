import RsoWriterKit
import SwiftUI

@main
struct WriterTouchApp: App {
    @StateObject private var model = WriterModel()

    var body: some Scene {
        WindowGroup {
            TouchWriterView(model: model)
                .onOpenURL { model.open($0) }
                .statusBarHidden(model.fullScreen)
        }
    }
}
