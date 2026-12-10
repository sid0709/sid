import SwiftUI
import WebKit

/// The tools of the page in front: print and PDF, full-page screenshots, link previews, downloads of `blob:` files, cookie
/// banners, the warning about dangerous sites. The store owns one (`BrowserStore.tools`); the views of the tools are in this folder.
@MainActor
final class PageTools: ObservableObject {
    unowned let store: BrowserStore

    init(store: BrowserStore) {
        self.store = store
    }

    /// A page script posted to one of this feature's channels. True when it was one of them.
    func receive(_ message: WKScriptMessage, from page: PageController) -> Bool {
        false
    }
}

/// The scripts of the page tools (`ScriptRegistry` installs them on every web view).
enum PageToolsScripts {
    static var all: [PageScript] { [] }
}

/// The rows the page menu gets for the tools (print, save as PDF, full-page screenshot).
struct PageToolsMenuGroup: View {
    let onPage: Bool

    var body: some View {
        EmptyView()
    }
}

/// What the tools draw over the page, between the bars (progress of a screenshot or a PDF).
struct PageToolsLayer: View {
    var body: some View {
        EmptyView()
    }
}

/// The groups of Settings the page tools add.
struct PageToolsSettingsGroup: View {
    var body: some View {
        EmptyView()
    }
}
