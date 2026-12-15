import Foundation

/// The person's choices about the bars, kept in the app's own defaults. The Android app has the same (`ChromePrefs`).
/// How the tab switcher lays the tabs out.
enum TabLayout: String, CaseIterable {
    case grid, list, stack, carousel
}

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

    /// Sid's page chat is on at all (`aiOn`): off, the browser is as it was before Sid.
    @Published var sidOn: Bool {
        didSet { defaults.set(sidOn, forKey: Keys.sidOn) }
    }

    /// Sid's button stands next to the address pill (`aiBtn`); off, the pill has its full width.
    @Published var sidButton: Bool {
        didSet { defaults.set(sidButton, forKey: Keys.sidButton) }
    }

    /// A shake of the device opens Sid with the summary of the page in front (`SidGestures.swift`).
    @Published var sidShake: Bool {
        didSet { defaults.set(sidShake, forKey: Keys.sidShake) }
    }

    /// A pinch in on a page at its smallest zoom opens Sid with the summary of the page (`SidGestures.swift`).
    @Published var sidPinch: Bool {
        didSet { defaults.set(sidPinch, forKey: Keys.sidPinch) }
    }

    /// The "Ask Sid" card of the new tab page was closed.
    @Published var sidTipHidden: Bool {
        didSet { defaults.set(sidTipHidden, forKey: Keys.sidTipHidden) }
    }

    /// Short vibrations on long presses and picks.
    @Published var haptics: Bool {
        didSet { defaults.set(haptics, forKey: Keys.haptics) }
    }

    /// How the tab switcher shows the open tabs: a grid of cards, a list, a stack, or a row to swipe through.
    @Published var tabLayout: TabLayout {
        didSet { defaults.set(tabLayout.rawValue, forKey: Keys.tabLayout) }
    }

    /// Pulling the page down offers new tab, reload and close tab (Chrome's picker) instead of reloading. Off by default.
    @Published var pullActions: Bool {
        didSet { defaults.set(pullActions, forKey: Keys.pullActions) }
    }

    private let defaults = UserDefaults.standard

    private enum Keys {
        static let barOnTop = "chrome.barOnTop"
        static let hideOnScroll = "chrome.hideOnScroll"
        static let gestureTipHidden = "chrome.gestureTipHidden"
        static let sidOn = "chrome.sidOn"
        static let sidButton = "chrome.sidButton"
        static let sidShake = "chrome.sidShake"
        static let sidPinch = "chrome.sidPinch"
        static let sidTipHidden = "chrome.sidTipHidden"
        static let haptics = "chrome.haptics"
        static let tabLayout = "chrome.tabLayout"
        static let pullActions = "chrome.pullActions"
    }

    private init() {
        barOnTop = defaults.bool(forKey: Keys.barOnTop)
        hideOnScroll = defaults.object(forKey: Keys.hideOnScroll) as? Bool ?? true
        gestureTipHidden = defaults.bool(forKey: Keys.gestureTipHidden)
        sidOn = defaults.object(forKey: Keys.sidOn) as? Bool ?? true
        sidButton = defaults.object(forKey: Keys.sidButton) as? Bool ?? true
        sidShake = defaults.object(forKey: Keys.sidShake) as? Bool ?? true
        sidPinch = defaults.object(forKey: Keys.sidPinch) as? Bool ?? true
        sidTipHidden = defaults.bool(forKey: Keys.sidTipHidden)
        haptics = defaults.object(forKey: Keys.haptics) as? Bool ?? true
        tabLayout = defaults.string(forKey: Keys.tabLayout).flatMap(TabLayout.init(rawValue:)) ?? .grid
        pullActions = defaults.bool(forKey: Keys.pullActions)
    }
}

import UIKit

/// A short vibration, unless the person turned haptics off in Settings. One generator of each strength is kept for the
/// life of the app, rather than made and dropped at each tap, so that the Taptic Engine is never asked by an object that is
/// already gone.
@MainActor
func sidHaptic(_ style: UIImpactFeedbackGenerator.FeedbackStyle = .medium) {
    guard ChromePrefs.shared.haptics else { return }
    let generator = hapticGenerators[style] ?? UIImpactFeedbackGenerator(style: style)
    hapticGenerators[style] = generator
    generator.impactOccurred()
}

@MainActor private var hapticGenerators: [UIImpactFeedbackGenerator.FeedbackStyle: UIImpactFeedbackGenerator] = [:]
