import SwiftUI
import WebKit

/// The reading tools of the page in front: find with a count, reader mode, translation and read aloud. The store owns one
/// (`BrowserStore.reading`); the views of the tools are in this folder.
@MainActor
final class ReadingTools: ObservableObject {
    unowned let store: BrowserStore

    init(store: BrowserStore) {
        self.store = store
    }

    /// A page script posted to one of this feature's channels. True when it was one of them.
    func receive(_ message: WKScriptMessage, from page: PageController) -> Bool {
        false
    }
}

/// The scripts of the reading tools (`ScriptRegistry` installs them on every web view).
enum ReadingToolsScripts {
    static var all: [PageScript] { [] }
}

/// The rows the page menu gets for reading (reader mode, translate, read aloud).
struct ReadingToolsMenuGroup: View {
    let onPage: Bool

    var body: some View {
        EmptyView()
    }
}

/// What the reading tools draw over the page, between the bars: the reader's bar, the read-aloud player, the translation banner.
struct ReadingToolsLayer: View {
    var body: some View {
        EmptyView()
    }
}

/// The groups of Settings the reading tools add.
struct ReadingToolsSettingsGroup: View {
    var body: some View {
        EmptyView()
    }
}
