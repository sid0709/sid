import Foundation

/// The person's choices about the page tools, kept in the app's own defaults (the Android app keeps its own).
final class PageToolsPrefs: ObservableObject {
    static let shared = PageToolsPrefs()

    /// The banners that ask about cookies are hidden, and the page they locked can be scrolled again. Sid never presses a
    /// button on them: the site is left with its own default.
    @Published var hideCookieBanners: Bool {
        didSet { defaults.set(hideCookieBanners, forKey: Keys.cookies) }
    }

    /// WebKit's warning about sites that are known to trick people. It applies to the tabs opened after a change.
    @Published var warnDangerousSites: Bool {
        didSet { defaults.set(warnDangerousSites, forKey: Keys.dangerous) }
    }

    /// A link that was pressed on shows what is behind it, above the choices of the link sheet.
    @Published var previewLinks: Bool {
        didSet { defaults.set(previewLinks, forKey: Keys.preview) }
    }

    private let defaults = UserDefaults.standard

    private enum Keys {
        static let cookies = "sid.pagetools.hideCookieBanners"
        static let dangerous = "sid.pagetools.warnDangerousSites"
        static let preview = "sid.pagetools.previewLinks"
    }

    private init() {
        hideCookieBanners = defaults.object(forKey: Keys.cookies) as? Bool ?? true
        warnDangerousSites = defaults.object(forKey: Keys.dangerous) as? Bool ?? true
        previewLinks = defaults.object(forKey: Keys.preview) as? Bool ?? true
    }
}
