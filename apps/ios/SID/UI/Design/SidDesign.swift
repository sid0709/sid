import SwiftUI
import UIKit

// The colours of the design, one set per look: light, dark, and the purple night of a private tab. The names and the
// values are those of the design prototype's `tokens.css` (`--bg`, `--wash`, `--pill`, ...); the Android app has the same.
// Read them with `@Environment(\.sid) private var sid` and write `sid.wash`, `sid.ink`, ...

struct SidPalette {
    let dark: Bool
    let isPrivate: Bool
    let brand: Color
    let accent: Color
    let ink: Color
    let muted: Color
    let paper: Color
    let bg: Color
    let wash: Color
    let line: Color
    /// The bars: translucent in the design, so over the page.
    let chrome: Color
    let pill: Color
    let sheet: Color
    let card: Color
    let scrim: Color
    let onAccent: Color
    let danger: Color
    let warn: Color
    let ok: Color

    /// `chrome` over `bg`: what the bars look like where nothing can show through them.
    var chromeSolid: Color { composite(chrome, over: bg) }
    /// `pill` over `chromeSolid`: the address pill.
    var pillSolid: Color { composite(pill, over: chromeSolid) }

    static let light = SidPalette(
        dark: false, isPrivate: false,
        brand: Color(hex: 0x5584FB), accent: Color(hex: 0x2750D6), ink: Color(hex: 0x0E1624), muted: Color(hex: 0x586478),
        paper: Color(hex: 0xFFFFFF), bg: Color(hex: 0xEEF1F7), wash: Color(hex: 0xF1F4F9), line: rgba(14, 22, 36, 0.10),
        chrome: rgba(250, 251, 254, 0.84), pill: rgba(14, 22, 36, 0.065), sheet: Color(hex: 0xFFFFFF), card: Color(hex: 0xFFFFFF),
        scrim: rgba(8, 14, 26, 0.44), onAccent: Color(hex: 0xFFFFFF), danger: Color(hex: 0xC42E1B), warn: Color(hex: 0x9A5200),
        ok: Color(hex: 0x157347))

    static let night = SidPalette(
        dark: true, isPrivate: false,
        brand: Color(hex: 0x5584FB), accent: Color(hex: 0x8FADFF), ink: Color(hex: 0xE9EDF5), muted: Color(hex: 0x9AA6BA),
        paper: Color(hex: 0x121722), bg: Color(hex: 0x0B0F16), wash: Color(hex: 0x1A202D), line: rgba(255, 255, 255, 0.10),
        chrome: rgba(16, 21, 31, 0.82), pill: rgba(255, 255, 255, 0.09), sheet: Color(hex: 0x171D2A), card: Color(hex: 0x1B2230),
        scrim: rgba(0, 0, 0, 0.58), onAccent: Color(hex: 0x0B1226), danger: Color(hex: 0xFF8B7B), warn: Color(hex: 0xF0B35C),
        ok: Color(hex: 0x6BD39B))

    static let privateNight = SidPalette(
        dark: true, isPrivate: true,
        brand: Color(hex: 0x5584FB), accent: Color(hex: 0xC6B4FF), ink: Color(hex: 0xF1ECFF), muted: Color(hex: 0xAAA0CB),
        paper: Color(hex: 0x191430), bg: Color(hex: 0x0F0C18), wash: Color(hex: 0x221C3B), line: rgba(190, 170, 255, 0.18),
        chrome: rgba(23, 18, 41, 0.84), pill: rgba(190, 170, 255, 0.15), sheet: Color(hex: 0x1E1836), card: Color(hex: 0x261F44),
        scrim: rgba(4, 2, 12, 0.62), onAccent: Color(hex: 0x17102E), danger: Color(hex: 0xFF8B7B), warn: Color(hex: 0xF0B35C),
        ok: Color(hex: 0x6BD39B))
}

/// `top` (with its own alpha) laid over `bottom`.
func composite(_ top: Color, over bottom: Color) -> Color {
    var tr: CGFloat = 0, tg: CGFloat = 0, tb: CGFloat = 0, ta: CGFloat = 0
    var br: CGFloat = 0, bg: CGFloat = 0, bb: CGFloat = 0, ba: CGFloat = 0
    UIColor(top).getRed(&tr, green: &tg, blue: &tb, alpha: &ta)
    UIColor(bottom).getRed(&br, green: &bg, blue: &bb, alpha: &ba)
    return Color(.sRGB, red: Double(tr * ta + br * (1 - ta)), green: Double(tg * ta + bg * (1 - ta)),
                 blue: Double(tb * ta + bb * (1 - ta)), opacity: 1)
}

private struct SidPaletteKey: EnvironmentKey {
    static let defaultValue = SidPalette.light
}

extension EnvironmentValues {
    var sid: SidPalette {
        get { self[SidPaletteKey.self] }
        set { self[SidPaletteKey.self] = newValue }
    }
}

/// The root of the app's look: puts the palette (light, dark, or the private tab's night) in the environment, and makes
/// the system's own parts (keyboard, status bar, alerts) follow it. Wrap the browser in it once.
struct SidThemeRoot<Content: View>: View {
    @EnvironmentObject private var store: BrowserStore
    @Environment(\.colorScheme) private var systemScheme
    private let content: Content

    init(@ViewBuilder content: () -> Content) { self.content = content() }

    var body: some View {
        let priv = store.state.privateMode
        let scheme = store.preferredScheme ?? systemScheme
        let palette: SidPalette = priv ? .privateNight : (scheme == .dark ? .night : .light)
        content
            .environment(\.sid, palette)
            .preferredColorScheme(priv ? .dark : store.preferredScheme)
            .tint(palette.accent)
    }
}
