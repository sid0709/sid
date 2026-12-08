import Foundation

/// The person's choices about the bars, kept in the app's own defaults. The Android app has the same (`ChromePrefs`).
final class ChromePrefs: ObservableObject {
    static let shared = ChromePrefs()

    /// The address bar sits above the page instead of above the toolbar at the bottom.
    @Published var barOnTop: Bool {
        didSet { defaults.set(barOnTop, forKey: Keys.barOnTop) }
    }

    /// The bars slide away while the page is read and come back when it is scrolled up.
    @Published var hideOnScroll: Bool {
        didSet { defaults.set(hideOnScroll, forKey: Keys.hideOnScroll) }
    }

    /// The gesture tip card of the new tab page was closed.
    @Published var gestureTipHidden: Bool {
        didSet { defaults.set(gestureTipHidden, forKey: Keys.gestureTipHidden) }
    }

    private let defaults = UserDefaults.standard

    private enum Keys {
        static let barOnTop = "chrome.barOnTop"
        static let hideOnScroll = "chrome.hideOnScroll"
        static let gestureTipHidden = "chrome.gestureTipHidden"
    }

    private init() {
        barOnTop = defaults.bool(forKey: Keys.barOnTop)
        hideOnScroll = defaults.object(forKey: Keys.hideOnScroll) as? Bool ?? true
        gestureTipHidden = defaults.bool(forKey: Keys.gestureTipHidden)
    }
}
