import SwiftUI
import UIKit

// The design kit of the agent mode: the "night" colours, text, small controls. Every number is taken from the design
// prototype (CSS px = pt) and from the Android version, so the two look alike.

enum Ag {
    static let bg = Color(hex: 0x060A14)
    static let ink = Color(hex: 0xEAF0FC)
    static let muted = Color(hex: 0x93A2C2)
    static let paper = Color(hex: 0x0A1020)
    static let card = Color(hex: 0x101A30)
    static let wash = Color(hex: 0x16213B)
    static let accent = Color(hex: 0x8FADFF)
    static let onAccent = Color(hex: 0x091030)
    static let sheet = Color(hex: 0x111B33)
    static let ok = Color(hex: 0x6BD39B)
    static let warn = Color(hex: 0xFFB84D)
    static let danger = Color(hex: 0xFF8B7B)
    static let brand = Color(hex: 0x5584FB)
    static let glow = Color(hex: 0x53D2F0)
    static let amber = Color(hex: 0xFFB020)
    static let mint = Color(hex: 0x2FBF7E)
    static let coral = Color(hex: 0xFF6B5E)

    static let pill = rgba(150, 180, 255, 0.10)
    static let line = rgba(150, 180, 255, 0.15)
    static let lineStrong = rgba(150, 180, 255, 0.20)
    static let white07 = rgba(255, 255, 255, 0.07)
    static let white08 = rgba(255, 255, 255, 0.08)
    static let white10 = rgba(255, 255, 255, 0.10)
    static let softText = Color(hex: 0xC5D1EC)
    static let dockBg = rgba(13, 21, 40, 0.74)
}

extension Color {
    init(hex: UInt32, opacity: Double = 1) {
        self.init(.sRGB, red: Double((hex >> 16) & 0xFF) / 255, green: Double((hex >> 8) & 0xFF) / 255, blue: Double(hex & 0xFF) / 255, opacity: opacity)
    }
}

func rgba(_ r: Double, _ g: Double, _ b: Double, _ a: Double) -> Color {
    Color(.sRGB, red: r / 255, green: g / 255, blue: b / 255, opacity: a)
}

/// color-mix(in srgb, a pct%, b)
func mix(_ a: Color, _ b: Color, _ pct: Double) -> Color {
    var ar: CGFloat = 0, ag: CGFloat = 0, ab: CGFloat = 0, aa: CGFloat = 0
    var br: CGFloat = 0, bg: CGFloat = 0, bb: CGFloat = 0, ba: CGFloat = 0
    UIColor(a).getRed(&ar, green: &ag, blue: &ab, alpha: &aa)
    UIColor(b).getRed(&br, green: &bg, blue: &bb, alpha: &ba)
    let p = CGFloat(pct)
    return Color(.sRGB, red: Double(ar * p + br * (1 - p)), green: Double(ag * p + bg * (1 - p)), blue: Double(ab * p + bb * (1 - p)), opacity: 1)
}

// MARK: - motion

extension Animation {
    /// cubic-bezier(.2,.8,.2,1): the prototype's `--ease`.
    static func agEase(_ duration: Double = 0.5) -> Animation { .timingCurve(0.2, 0.8, 0.2, 1, duration: duration) }
    /// cubic-bezier(.34,1.4,.5,1): the prototype's `--spring`.
    static func agSpring(_ duration: Double = 0.45) -> Animation { .timingCurve(0.34, 1.4, 0.5, 1, duration: duration) }
}

// MARK: - text

/// A CSS font-weight (100-900) as a system font weight, kept continuous so 740 is not 700.
private func agWeight(_ w: Int) -> UIFont.Weight {
    let table: [(Int, CGFloat)] = [(100, -0.8), (200, -0.6), (300, -0.4), (400, 0), (500, 0.23), (600, 0.3), (700, 0.4), (800, 0.56), (900, 0.62)]
    let v = min(900, max(100, w))
    for i in 1..<table.count where v <= table[i].0 {
        let (w0, a) = table[i - 1], (w1, b) = table[i]
        return UIFont.Weight(rawValue: a + (b - a) * CGFloat(v - w0) / CGFloat(w1 - w0))
    }
    return UIFont.Weight(rawValue: 0.62)
}

func agFont(_ size: CGFloat, _ weight: Int = 400, tnum: Bool = false) -> Font {
    var f = Font(UIFont.systemFont(ofSize: size, weight: agWeight(weight)) as CTFont)
    if tnum { f = f.monospacedDigit() }
    return f
}

private var lineHeights: [CGFloat: CGFloat] = [:]

/// The height of one line of the system font at [size] (what a line is before CSS line-height changes it).
func agNaturalLine(_ size: CGFloat) -> CGFloat {
    if let h = lineHeights[size] { return h }
    let h = UIFont.systemFont(ofSize: size).lineHeight
    lineHeights[size] = h
    return h
}

/// Text with the prototype's numbers: size, CSS weight, line-height as a multiple, letter-spacing in em.
/// Lines are centred in their line box, like CSS half-leading.
struct AgText: View {
    let text: String
    var size: CGFloat = 14
    var weight: Int = 400
    var color: Color = Ag.ink
    var lh: CGFloat = 1.45
    var ls: CGFloat = 0
    var align: TextAlignment = .leading
    var maxLines: Int? = nil
    var tnum = false
    var strike = false

    init(_ text: String, size: CGFloat = 14, weight: Int = 400, color: Color = Ag.ink, lh: CGFloat = 1.45, ls: CGFloat = 0,
         align: TextAlignment = .leading, maxLines: Int? = nil, tnum: Bool = false, strike: Bool = false) {
        self.text = text
        self.size = size
        self.weight = weight
        self.color = color
        self.lh = lh
        self.ls = ls
        self.align = align
        self.maxLines = maxLines
        self.tnum = tnum
        self.strike = strike
    }

    var body: some View {
        AgLines(size: size, lh: lh, maxLines: maxLines, align: align) {
            Text(text)
                .font(agFont(size, weight, tnum: tnum))
                .foregroundStyle(color)
                .tracking(ls * size)
                .strikethrough(strike, color: color)
        }
    }
}

/// Styled text (an AttributedString with its own colours and weights) in the same line box rules as AgText.
struct AgRich: View {
    let text: AttributedString
    var size: CGFloat = 14
    var color: Color = Ag.ink
    var lh: CGFloat = 1.45
    var align: TextAlignment = .leading

    init(_ text: AttributedString, size: CGFloat = 14, color: Color = Ag.ink, lh: CGFloat = 1.45, align: TextAlignment = .leading) {
        self.text = text
        self.size = size
        self.color = color
        self.lh = lh
        self.align = align
    }

    var body: some View {
        AgLines(size: size, lh: lh, maxLines: nil, align: align) {
            Text(text).font(agFont(size, 400)).foregroundStyle(color)
        }
    }
}

/// Gives text the CSS line box: [lh] times the size per line, the glyphs centred in it.
struct AgLines<Content: View>: View {
    let size: CGFloat
    let lh: CGFloat
    let maxLines: Int?
    let align: TextAlignment
    @ViewBuilder let content: () -> Content

    var body: some View {
        let natural = agNaturalLine(size)
        let target = size * lh
        let extra = target - natural
        let frameAlign: Alignment = align == .center ? .center : (align == .trailing ? .trailing : .leading)
        if extra >= 0 {
            content()
                .lineSpacing(extra)
                .lineLimit(maxLines)
                .multilineTextAlignment(align)
                .fixedSize(horizontal: false, vertical: true)
                .padding(.vertical, extra / 2)
        } else if maxLines == 1 {
            content()
                .lineLimit(1)
                .multilineTextAlignment(align)
                .fixedSize(horizontal: false, vertical: true)
                .frame(height: target, alignment: frameAlign)
        } else {
            content()
                .lineSpacing(extra)
                .lineLimit(maxLines)
                .multilineTextAlignment(align)
                .fixedSize(horizontal: false, vertical: true)
        }
    }
}

// MARK: - taps and surfaces

/// The press-in of the prototype (scale .95), no highlight.
struct AgPress: ButtonStyle {
    var scale: CGFloat = 0.95
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .scaleEffect(configuration.isPressed ? scale : 1)
            .animation(.easeOut(duration: 0.12), value: configuration.isPressed)
    }
}

extension View {
    /// A tap with the press-in. Use [scale] 1 where the press should not show.
    func agTap(scale: CGFloat = 0.95, _ action: @escaping () -> Void) -> some View {
        Button(action: action) { self.contentShape(Rectangle()) }
            .buttonStyle(AgPress(scale: scale))
    }

    /// The card surface of the home: the card colour with a faint top sheen and a 1pt inset line.
    func agCard(radius: CGFloat = 22, bg: Color = Ag.card, line: Color = Ag.line, lineWidth: CGFloat = 1) -> some View {
        let shape = RoundedRectangle(cornerRadius: radius)
        return self
            .background {
                ZStack {
                    shape.fill(bg)
                    shape.fill(LinearGradient(stops: [.init(color: .white.opacity(0.04), location: 0), .init(color: .white.opacity(0), location: 0.5), .init(color: .white.opacity(0), location: 1)], startPoint: .top, endPoint: .bottom))
                }
            }
            .clipShape(shape)
            .overlay(shape.strokeBorder(line, lineWidth: lineWidth))
    }

    /// A drop shadow like `box-shadow: 0 y blur colour` (blur is the CSS blur radius).
    func agShadow(_ color: Color, blur: CGFloat, y: CGFloat = 0) -> some View {
        shadow(color: color, radius: blur / 2, x: 0, y: y)
    }
}

// MARK: - the toggle (.sw)

struct AgSwitch: View {
    let on: Bool
    let onChange: (Bool) -> Void

    init(on: Bool, onChange: @escaping (Bool) -> Void) {
        self.on = on
        self.onChange = onChange
    }

    var body: some View {
        ZStack(alignment: .leading) {
            Capsule().fill(on ? Ag.accent : Ag.muted.opacity(0.38))
            Circle().fill(.white).frame(width: 27, height: 27)
                .shadow(color: .black.opacity(0.3), radius: 2.5, y: 2)
                .offset(x: on ? 22 : 2)
        }
        .frame(width: 51, height: 31)
        .animation(.spring(response: 0.3, dampingFraction: 0.62), value: on)
        .contentShape(Capsule())
        .onTapGesture { onChange(!on) }
        .accessibilityAddTraits(.isButton)
    }
}

// MARK: - small shapes

struct Dot: View {
    var color: Color
    var size: CGFloat = 6
    var body: some View { Circle().fill(color).frame(width: size, height: size) }
}

/// A small ring that turns: the "working" mark.
struct Spinner: View {
    var color: Color = Ag.glow
    var size: CGFloat = 13
    var stroke: CGFloat = 2.4

    var body: some View {
        TimelineView(.animation) { tl in
            let r = tl.date.timeIntervalSinceReferenceDate.truncatingRemainder(dividingBy: 0.8) / 0.8 * 360
            Circle()
                .trim(from: 0, to: 0.75)
                .stroke(color, style: StrokeStyle(lineWidth: stroke, lineCap: .butt))
                .rotationEffect(.degrees(r))
                .frame(width: size - stroke, height: size - stroke)
                .frame(width: size, height: size)
        }
    }
}

// MARK: - wrapping rows (CSS flex-wrap)

/// Puts its children in rows and wraps to the next row when one does not fit.
struct AgFlow: Layout {
    var hSpacing: CGFloat = 8
    var vSpacing: CGFloat = 8

    private func rows(_ subviews: Subviews, width: CGFloat) -> (sizes: [CGSize], lines: [[Int]]) {
        let sizes = subviews.map { $0.sizeThatFits(ProposedViewSize(width: width.isFinite ? width : nil, height: nil)) }
        var lines: [[Int]] = [[]]
        var x: CGFloat = 0
        for (i, s) in sizes.enumerated() {
            if x > 0, x + s.width > width + 0.5 { lines.append([]); x = 0 }
            lines[lines.count - 1].append(i)
            x += s.width + hSpacing
        }
        return (sizes, lines)
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let w = proposal.width ?? .infinity
        let (sizes, lines) = rows(subviews, width: w)
        var height: CGFloat = 0
        var widest: CGFloat = 0
        for line in lines where !line.isEmpty {
            height += line.map { sizes[$0].height }.max() ?? 0
            widest = max(widest, line.reduce(0) { $0 + sizes[$1].width } + hSpacing * CGFloat(line.count - 1))
        }
        height += vSpacing * CGFloat(max(0, lines.filter { !$0.isEmpty }.count - 1))
        return CGSize(width: proposal.width ?? widest, height: height)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        let (sizes, lines) = rows(subviews, width: bounds.width)
        var y = bounds.minY
        for line in lines where !line.isEmpty {
            var x = bounds.minX
            let h = line.map { sizes[$0].height }.max() ?? 0
            for i in line {
                subviews[i].place(at: CGPoint(x: x, y: y), anchor: .topLeading, proposal: ProposedViewSize(sizes[i]))
                x += sizes[i].width + hSpacing
            }
            y += h + vSpacing
        }
    }
}
