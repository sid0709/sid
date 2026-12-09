import SwiftUI

// What the tab switcher's files share: the curve of the design that no other screen has, its text as the CSS writes it,
// the press fill of a button, the CSS box-shadow and ring, the size of the foot, and where a control is so that a popover
// can open from it. Every number in the switcher comes from the prototype's `overlays.css`.

extension Animation {
    /// The design's `--ease-in` (`tokens.css`): a card leaving.
    static func switcherEaseIn(_ seconds: Double) -> Animation { .timingCurve(0.4, 0, 1, 1, duration: seconds) }
}

/// Text as the CSS writes it: `size` in points, `weight` as a number, `spacing` as a fraction of the size (`-.012em` is
/// -0.012) and `line` as a multiple of the size (the design's body is 1.45). One line ends in an ellipsis, more wrap.
struct SwitcherText: View {
    private let text: String
    private let size: CGFloat
    private let weight: Int
    private let color: Color
    private let spacing: CGFloat
    private let line: CGFloat
    private let align: TextAlignment
    private let maxLines: Int?

    init(_ text: String, size: CGFloat, weight: Int = 400, color: Color, spacing: CGFloat = 0, line: CGFloat = 1.45,
         align: TextAlignment = .leading, maxLines: Int? = nil) {
        self.text = text
        self.size = size
        self.weight = weight
        self.color = color
        self.spacing = spacing
        self.line = line
        self.align = align
        self.maxLines = maxLines
    }

    var body: some View {
        AgText(text, size: size, weight: weight, color: color, lh: line, ls: spacing, align: align, maxLines: maxLines)
    }
}

/// A button that fills with `pressed` while a finger is on it (the design's `:active`), in the shape given. It has no
/// other feedback.
struct SwitcherPress<S: Shape>: ButtonStyle {
    let shape: S
    var rest: Color = .clear
    let pressed: Color

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .background(configuration.isPressed ? pressed : rest, in: shape)
            .contentShape(shape)
    }
}

/// A button that shows nothing of its own while a finger is on it (the design's `.seg button` has no `:active`).
struct SwitcherBare: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View { configuration.label }
}

/// A button that gets a little smaller while pressed (`.fab:active`: `scale(.95)` over .15 s).
struct SwitcherLift: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .scaleEffect(configuration.isPressed ? 0.95 : 1)
            .animation(.agEase(0.15), value: configuration.isPressed)
    }
}

/// What a card or a popover stands on: its fill, a CSS `box-shadow` (`shade` blurred by `blur` and moved down by `dy`)
/// and a CSS ring (`0 0 0 Npx`: a line `width` thick around the outside of the shape).
struct SwitcherSurface: View {
    let fill: Color
    let radius: CGFloat
    let shade: Color
    let blur: CGFloat
    let dy: CGFloat
    let ring: Color
    let width: CGFloat

    var body: some View {
        ZStack {
            RoundedRectangle(cornerRadius: radius).fill(fill).agShadow(shade, blur: blur, y: dy)
            RoundedRectangle(cornerRadius: radius + width / 2).stroke(ring, lineWidth: width).padding(-width / 2)
        }
    }
}

/// The size of the foot (`.sw-foot`): 26 pt above its buttons, the 54 pt New tab button, and below it 8 pt on top of the
/// home indicator's zone, which is at least 8 pt high (`--sb`).
@MainActor
enum SwitcherFootMetrics {
    static let top: CGFloat = 26
    static let button: CGFloat = 54

    /// From the buttons down to the bottom of the safe area: 8 pt, and 8 more where there is no home indicator to rest on.
    static var below: CGFloat { 8 + max(0, 8 - sheetBottomInset()) }

    /// From the top of the foot to the bottom of the safe area.
    static var height: CGFloat { top + button + below }
}

/// The name of the coordinate space the switcher's popovers, and the places they open from, are measured in.
let switcherSpace = "switcher"

/// Where a control is in the switcher, kept so that a popover can open from it. It is a class, and not state, so that a
/// card that moves while the grid scrolls does not make anything draw again.
final class SwitcherAnchor {
    var frame = CGRect.zero
}

extension View {
    /// Keeps `anchor` up to date with where this view sits in the switcher.
    func switcherAnchor(_ anchor: SwitcherAnchor) -> some View {
        onGeometryChange(for: CGRect.self, of: { $0.frame(in: .named(switcherSpace)) }, action: { anchor.frame = $0 })
    }
}
