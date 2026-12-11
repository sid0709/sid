import SwiftUI
import UIKit
import WidgetKit

// Sid's widgets: a search widget for the Home Screen and the Lock Screen, and a quick action of the person's choice. They only
// open the app with a `sid://` link that the app already carries out (`BrowserStore.handleIncoming`); they read nothing of the
// app's (no tabs, no history, no pages), so they need no shared container and show the same to everyone.

@main
struct SidWidgets: WidgetBundle {
    var body: some Widget {
        SearchWidget()
        QuickActionWidget()
    }
}

/// The colours of Sid's design for the widgets, which cannot reach the app's code: the values of `SidPalette.light` and
/// `SidPalette.night` (`SID/UI/Design/SidDesign.swift`), and the purple night of a private tab for its button.
enum WidgetPalette {
    static let brand = Color(UIColor(hex: 0x5584FB))
    static let accent = dynamic(light: 0x2750D6, dark: 0x8FADFF)
    static let ink = dynamic(light: 0x0E1624, dark: 0xE9EDF5)
    static let muted = dynamic(light: 0x586478, dark: 0x9AA6BA)
    /// The ground of the widget (`bg`).
    static let ground = dynamic(light: 0xEEF1F7, dark: 0x0B0F16)
    /// What stands on the ground: the search pill and the buttons (`card`).
    static let card = dynamic(light: 0xFFFFFF, dark: 0x1B2230)
    static let privateWash = Color(UIColor(hex: 0x221C3B))
    static let privateInk = Color(UIColor(hex: 0xC6B4FF))

    private static func dynamic(light: UInt32, dark: UInt32) -> Color {
        Color(UIColor { traits in UIColor(hex: traits.userInterfaceStyle == .dark ? dark : light) })
    }
}

private extension UIColor {
    convenience init(hex: UInt32) {
        self.init(
            red: CGFloat((hex >> 16) & 0xFF) / 255, green: CGFloat((hex >> 8) & 0xFF) / 255, blue: CGFloat(hex & 0xFF) / 255,
            alpha: 1)
    }
}

/// The Sid mark (the app's `SidMark`, kept as a vector image in the widgets' asset catalog), in one colour.
struct WidgetMark: View {
    var width: CGFloat

    var body: some View {
        Image("SidMark")
            .renderingMode(.template)
            .resizable()
            .aspectRatio(82.56 / 100, contentMode: .fit)
            .frame(width: width)
            .accessibilityHidden(true)
    }
}

/// The widgets show the same thing all the time: one entry, never renewed.
struct StillEntry: TimelineEntry {
    let date: Date
}

struct StillProvider: TimelineProvider {
    func placeholder(in context: Context) -> StillEntry { StillEntry(date: .now) }

    func getSnapshot(in context: Context, completion: @escaping (StillEntry) -> Void) {
        completion(StillEntry(date: .now))
    }

    func getTimeline(in context: Context, completion: @escaping (Timeline<StillEntry>) -> Void) {
        completion(Timeline(entries: [StillEntry(date: .now)], policy: .never))
    }
}
