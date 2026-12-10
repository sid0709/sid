import SwiftUI
import WebKit

/// The colours reader view can have. `auto` follows the app's own look.
enum ReaderTheme: String, CaseIterable {
    case auto, light, sepia, dark
}

/// The letters of reader view: the system's sans, or the system's serif (New York).
enum ReaderFont: String, CaseIterable {
    case sans, serif
}

/// The person's choices for reader view, kept in the app's own defaults.
final class ReaderPrefs: ObservableObject {
    static let shared = ReaderPrefs()

    /// The sizes of the text, in points, from the smallest to the largest.
    static let sizes = [15, 17, 19, 21, 23, 26, 30]

    @Published var theme: ReaderTheme {
        didSet { defaults.set(theme.rawValue, forKey: Keys.theme) }
    }

    @Published var font: ReaderFont {
        didSet { defaults.set(font.rawValue, forKey: Keys.font) }
    }

    /// The place of the size in `sizes`.
    @Published var sizeStep: Int {
        didSet { defaults.set(sizeStep, forKey: Keys.size) }
    }

    var size: Int { Self.sizes[min(max(sizeStep, 0), Self.sizes.count - 1)] }
    var canShrink: Bool { sizeStep > 0 }
    var canGrow: Bool { sizeStep < Self.sizes.count - 1 }

    /// What the page script is given (`theme`, `font`, `size`).
    var options: [String: Any] { ["theme": theme.rawValue, "font": font.rawValue, "size": size] }

    private let defaults = UserDefaults.standard

    private enum Keys {
        static let theme = "sid.reader.theme"
        static let font = "sid.reader.font"
        static let size = "sid.reader.size"
    }

    private init() {
        theme = defaults.string(forKey: Keys.theme).flatMap(ReaderTheme.init(rawValue:)) ?? .auto
        font = defaults.string(forKey: Keys.font).flatMap(ReaderFont.init(rawValue:)) ?? .sans
        let step = defaults.object(forKey: Keys.size) as? Int ?? 2
        sizeStep = min(max(step, 0), Self.sizes.count - 1)
    }
}

/// Reader view: the page's article, alone, in the letters and colours the person chose. The page script (`ReaderScript`) shows
/// a cleaned copy of the article in place of the page and hides the page itself, so leaving gives the page back as it was.
extension ReadingTools {
    /// Whether the tab in front is in reader view.
    var readerIsOn: Bool {
        guard let id = store.state.active?.id else { return false }
        return readerTabs.contains(id)
    }

    func toggleReader() {
        guard let page = store.activePage else { return }
        if readerTabs.contains(page.tabID) { exitReader(page) } else { enterReader(page) }
    }

    func enterReader(_ page: PageController) {
        Task {
            let result = await page.call(ReaderScript.source + ReaderScript.enter, ["options": readerPrefs.options]) as? [String: Any]
            guard result?["ok"] as? Bool == true else {
                store.toast(t("ios_rd_unavailable"))
                return
            }
            setReader(true, for: page.tabID)
            sidHaptic(.light)
        }
    }

    func exitReader(_ page: PageController) {
        readerPanelOpen = false
        setReader(false, for: page.tabID)
        if speakingTab == page.tabID { speaker.stop() }
        Task { await page.call(ReaderScript.source + ReaderScript.exit) }
    }

    /// Sends the person's choices to the page in reader view.
    func applyReaderLooks() {
        guard let page = store.activePage, readerTabs.contains(page.tabID) else { return }
        Task { await page.call(ReaderScript.source + ReaderScript.apply, ["options": readerPrefs.options]) }
    }

    func stepReaderSize(_ delta: Int) {
        let next = readerPrefs.sizeStep + delta
        guard next >= 0, next < ReaderPrefs.sizes.count else { return }
        readerPrefs.sizeStep = next
        applyReaderLooks()
    }

    func setReaderTheme(_ theme: ReaderTheme) {
        readerPrefs.theme = theme
        applyReaderLooks()
    }

    func setReaderFont(_ font: ReaderFont) {
        readerPrefs.font = font
        applyReaderLooks()
    }
}
