import SwiftUI

// What the bars, menus and the new tab page of the browser screen share: the design's motion curves, its text, its
// shadow and the room under the toolbar. Every number is taken from the design prototype (CSS px = pt) and from the
// Android app (`ChromeStyle.kt`), so the two look alike.

extension Animation {
    /// The design's `--ease`: how its bars, sheets and menus move.
    static func chromeEase(_ seconds: Double) -> Animation { .timingCurve(0.2, 0.8, 0.2, 1, duration: seconds) }

    /// The design's `--spring`: the same ease with a little overshoot, for things that pop.
    static func chromeSpring(_ seconds: Double) -> Animation { .timingCurve(0.34, 1.4, 0.5, 1, duration: seconds) }
}

/// Text as the design sets it: `size` in pt (CSS px), `weight` as CSS gives it, `spacing` as `letter-spacing` in em, and a
/// line box of `line` times the size (the page's 1.45 unless the CSS says otherwise), the glyphs centred in it. Nothing
/// comes from the system's type styles.
struct ChromeText: View {
    @Environment(\.sid) private var sid
    let text: String
    var size: CGFloat
    var weight: Int
    var color: Color?
    var spacing: CGFloat
    var line: CGFloat
    var maxLines: Int?
    var align: TextAlignment
    var tabular: Bool

    init(
        _ text: String, _ size: CGFloat, weight: Int = 400, color: Color? = nil, spacing: CGFloat = 0, line: CGFloat = 1.45,
        maxLines: Int? = nil, align: TextAlignment = .leading, tabular: Bool = false
    ) {
        self.text = text
        self.size = size
        self.weight = weight
        self.color = color
        self.spacing = spacing
        self.line = line
        self.maxLines = maxLines
        self.align = align
        self.tabular = tabular
    }

    var body: some View {
        AgText(
            text, size: size, weight: weight, color: color ?? sid.ink, lh: line, ls: spacing, align: align,
            maxLines: maxLines, tnum: tabular)
    }
}

/// A button that shows nothing on a press: the design gives most of its buttons no press style, or draws its own.
struct ChromeFlat: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View { configuration.label }
}

/// The design's `--shadow`: a soft drop shadow and a hairline ring around `shape`, in the colours of the look in force.
private struct ChromeShadow<S: InsettableShape>: ViewModifier {
    @Environment(\.sid) private var sid
    let shape: S
    let lift: CGFloat

    func body(content: Content) -> some View {
        let drop = sid.dark ? Color.black.opacity(0.5) : rgba(10, 20, 40, 0.16)
        let ring = sid.dark ? Color.white.opacity(0.07) : rgba(14, 22, 36, 0.06)
        content
            // `box-shadow: 0 10px 30px`: the blur of 30 is a radius of 15 here.
            .shadow(color: drop, radius: 15, x: 0, y: lift)
            .overlay(shape.inset(by: -0.5).stroke(ring, lineWidth: 1))
    }
}

extension View {
    /// The design's `--shadow` around `shape` (`lift` is the CSS offset down).
    func chromeShadow<S: InsettableShape>(_ shape: S, lift: CGFloat = 10) -> some View {
        modifier(ChromeShadow(shape: shape, lift: lift))
    }
}

private struct ChromeRoomKey: EnvironmentKey {
    static let defaultValue: CGFloat = 0
}

extension EnvironmentValues {
    /// The design's `--sb`, less what the safe area already gives: the room the toolbar needs under it is the gesture bar's,
    /// and at least 8 pt. The screen pads for the safe area itself, so this is only what is missing (the browser screen sets it).
    var chromeRoom: CGFloat {
        get { self[ChromeRoomKey.self] }
        set { self[ChromeRoomKey.self] = newValue }
    }
}


/// The room the bars take at the top and the foot of the page. The page is drawn behind the bars (they are glass) and keeps
/// its content out of this room, so that its first and last lines can be read and the rest shows through the glass.
struct PageInsets: Equatable {
    var top: CGFloat = 0
    var bottom: CGFloat = 0
}

private struct PageInsetsKey: EnvironmentKey {
    static let defaultValue = PageInsets()
}

extension EnvironmentValues {
    var pageInsets: PageInsets {
        get { self[PageInsetsKey.self] }
        set { self[PageInsetsKey.self] = newValue }
    }
}
