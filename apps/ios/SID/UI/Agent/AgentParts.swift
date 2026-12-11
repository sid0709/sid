import SwiftUI

// Small controls shared by the panes and the sheets: status chips, tags, buttons, the 3-way switch, the sample picture.

/// CSS hsl() (hue in degrees, s and l 0...1) as a colour.
func hsl(_ h: Double, _ s: Double, _ l: Double) -> Color {
    let v = l + s * min(l, 1 - l)
    let sb = v == 0 ? 0 : 2 * (1 - l / v)
    return Color(hue: (h.truncatingRemainder(dividingBy: 360)) / 360, saturation: sb, brightness: v)
}

func hostHue(_ host: String) -> Double {
    switch host {
    case "news.example": return 8
    case "docs.example": return 222
    case "recipes.example": return 148
    case "club.example": return 175
    default: return 215
    }
}

func devLabel(_ m: AgMission) -> String {
    switch m.device {
    case .mac: return "On your Mac"
    case .cloud: return "On a server"
    case .phone: return "On this phone"
    }
}

/// The `.ms-st` status chip.
struct StatusChip: View {
    let text: String
    let bg: Color
    let fg: Color
    var icon: String? = nil
    var dot = false

    init(_ text: String, bg: Color, fg: Color, icon: String? = nil, dot: Bool = false) {
        self.text = text
        self.bg = bg
        self.fg = fg
        self.icon = icon
        self.dot = dot
    }

    var body: some View {
        HStack(spacing: 6) {
            if dot { Dot(color: fg, size: 7) }
            if let icon { AgIcon(icon, size: 14, tint: fg) }
            AgText(text, size: 12, weight: 720, color: fg, lh: 1.2, maxLines: 1, tnum: true)
        }
        .padding(.horizontal, 10)
        .frame(height: 24)
        .background(Capsule().fill(bg))
    }
}

/// The chip of a mission state: text, background, foreground.
func stateChip(_ state: AgMState, stepWait: Bool = false) -> (String, Color, Color) {
    if stepWait { return ("Step done", rgba(255, 255, 255, 0.10), Ag.ink) }
    switch state {
    case .running: return ("Running", rgba(85, 132, 251, 0.24), Color(hex: 0xA9C0FF))
    case .paused: return ("Paused", rgba(255, 255, 255, 0.10), Ag.ink)
    case .needs: return ("Needs you", rgba(255, 176, 32, 0.20), Color(hex: 0xFFC766))
    case .done: return ("Done", rgba(47, 191, 126, 0.20), Color(hex: 0x7BDDAA))
    case .stopped: return ("Stopped", rgba(255, 255, 255, 0.07), Ag.muted)
    case .queued: return ("Queued", rgba(255, 255, 255, 0.10), Ag.ink)
    default: return ("Blocked", rgba(255, 107, 94, 0.18), Color(hex: 0xFF9D8F))
    }
}

/// The `.tg` tag: kind 0 memory, 1 "just said", 2 page, 3 plain, 4 time.
struct TgTag: View {
    let text: String
    let kind: Int

    init(_ text: String, kind: Int) {
        self.text = text
        self.kind = kind
    }

    var body: some View {
        let (bg, fg): (Color, Color) = {
            switch kind {
            case 0: return (rgba(85, 132, 251, 0.22), Color(hex: 0xA9C0FF))
            case 1: return (rgba(47, 191, 126, 0.18), Color(hex: 0x7BDDAA))
            case 2: return (rgba(255, 255, 255, 0.08), Color(hex: 0xB6C2DD))
            default: return (Ag.wash, Ag.muted)
            }
        }()
        AgText(text, size: 11.5, weight: 720, color: fg, lh: 1.1, maxLines: 1)
            .padding(.horizontal, 8)
            .frame(height: 21)
            .background(Capsule().fill(bg))
    }
}

enum AgBtnKind { case normal, primary, danger }

/// The `.btn.sm` pill button (and, with height 50, the wide `.btn`). `fill` makes it as wide as its row.
struct AgBtn: View {
    let label: String
    var kind: AgBtnKind = .normal
    var icon: String? = nil
    var height: CGFloat = 40
    var radius: CGFloat = 20
    var size: CGFloat = 13.5
    var padH: CGFloat = 14
    var bg: Color? = nil
    var iconSize: CGFloat = 16
    var fill = false
    let action: () -> Void

    init(_ label: String, kind: AgBtnKind = .normal, icon: String? = nil, height: CGFloat = 40, radius: CGFloat = 20, size: CGFloat = 13.5,
         padH: CGFloat = 14, bg: Color? = nil, iconSize: CGFloat = 16, fill: Bool = false, action: @escaping () -> Void) {
        self.label = label
        self.kind = kind
        self.icon = icon
        self.height = height
        self.radius = radius
        self.size = size
        self.padH = padH
        self.bg = bg
        self.iconSize = iconSize
        self.fill = fill
        self.action = action
    }

    var body: some View {
        let fg: Color = kind == .primary ? .white : (kind == .danger ? Ag.danger : Ag.ink)
        let fillColor = bg ?? (kind == .primary ? Ag.brand : Ag.wash)
        HStack(spacing: 8) {
            if let icon { AgIcon(icon, size: iconSize, tint: fg) }
            AgText(label, size: size, weight: 700, color: fg, lh: 1.2, maxLines: 1)
        }
        .padding(.horizontal, padH)
        .frame(maxWidth: fill ? .infinity : nil)
        .frame(height: height)
        // iOS 26: a glass button, the brand colour strong for the main one
        .agPane(RoundedRectangle(cornerRadius: radius), fill: fillColor, tint: kind == .primary && bg == nil ? Ag.brand.opacity(0.9) : nil, interactive: true)
        .agTap(action)
    }
}

/// The 3-way switch with a knob that springs from one side to the other (leash, permissions).
struct Seg3: View {
    let labels: [String]
    let selected: Int
    let onSelect: (Int) -> Void
    var icons: [String]? = nil

    init(labels: [String], selected: Int, icons: [String]? = nil, onSelect: @escaping (Int) -> Void) {
        self.labels = labels
        self.selected = selected
        self.icons = icons
        self.onSelect = onSelect
    }

    var body: some View {
        GeometryReader { geo in
            let n = CGFloat(labels.count)
            let cell = (geo.size.width - 6 - 2 * (n - 1)) / n
            ZStack(alignment: .topLeading) {
                Seg3Knob(width: cell)
                    .offset(x: 3 + (cell + 2) * CGFloat(selected), y: 3)
                    .animation(.agSpring(0.45), value: selected)
                HStack(spacing: 2) {
                    ForEach(Array(labels.enumerated()), id: \.offset) { i, l in
                        let on = i == selected
                        HStack(spacing: 5) {
                            if let icons { AgIcon(icons[i], size: 15, tint: on ? .white : Ag.muted) }
                            AgText(l, size: 13, weight: 700, color: on ? .white : Ag.muted, lh: 1.2, align: .center)
                        }
                        .padding(.horizontal, 4)
                        .frame(width: cell, height: 42)
                        .contentShape(Rectangle())
                        .onTapGesture { onSelect(i) }
                    }
                }
                .padding(3)
            }
        }
        .frame(height: 48)
        .background(RoundedRectangle(cornerRadius: 16).fill(Ag.white07))
    }
}

/// The knob of Seg3: the brand gradient before iOS 26, a bead of brand-tinted glass on iOS 26.
private struct Seg3Knob: View {
    let width: CGFloat

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 13)
        if SidGlassSystem.isLiquid {
            Color.clear
                .frame(width: width, height: 42)
                .agGlassOnly(shape, tint: Ag.brand.opacity(0.85))
        } else {
            shape
                .fill(LinearGradient(colors: [Color(hex: 0x3A60DA), Ag.brand], startPoint: .topLeading, endPoint: .bottomTrailing))
                .frame(width: width, height: 42)
                .shadow(color: rgba(85, 132, 251, 0.5), radius: 4, y: 3)
        }
    }
}

/// The sample picture of the prototype (`.w-img`): a hue gradient, a mountain line and a pale sun.
struct AgImg: View {
    let ih: Int
    var ratio: CGFloat = 16.0 / 9.0
    var radius: CGFloat = 14

    init(ih: Int, ratio: CGFloat = 16.0 / 9.0, radius: CGFloat = 14) {
        self.ih = ih
        self.ratio = ratio
        self.radius = radius
    }

    var body: some View {
        Canvas { ctx, size in
            let w = size.width, h = size.height
            let rect = CGRect(origin: .zero, size: size)
            ctx.fill(Path(rect), with: .linearGradient(
                Gradient(colors: [hsl(Double(ih), 0.72, 0.64), hsl(Double((ih + 46) % 360), 0.62, 0.38)]),
                startPoint: .zero, endPoint: CGPoint(x: w, y: h)))
            let mh = h * 0.46
            let top = h + h * 0.02 - mh
            func p(_ x: CGFloat, _ y: CGFloat) -> CGPoint { CGPoint(x: -w * 0.1 + (w * 1.2) * x, y: top + mh * y) }
            var mountain = Path()
            mountain.move(to: p(0, 0.6))
            for (x, y) in [(0.16, 0.3), (0.30, 0.52), (0.48, 0.14), (0.66, 0.48), (0.82, 0.26), (1.0, 0.54), (1.0, 1.0), (0.0, 1.0)] {
                mountain.addLine(to: p(CGFloat(x), CGFloat(y)))
            }
            mountain.closeSubpath()
            ctx.fill(mountain, with: .linearGradient(Gradient(colors: [.clear, .black.opacity(0.34)]), startPoint: CGPoint(x: 0, y: top), endPoint: CGPoint(x: 0, y: top + mh)))
            let r = w * 0.10
            ctx.fill(Path(ellipseIn: CGRect(x: w * (1 - 0.12 - 0.10) - r + r, y: h * 0.14, width: r * 2, height: r * 2)), with: .color(.white.opacity(0.55)))
        }
        .aspectRatio(ratio, contentMode: .fit)
        .clipShape(RoundedRectangle(cornerRadius: radius))
    }
}

/// A section title of the missions pane: "Your turn 1".
struct SectionTitle: View {
    let text: String
    let count: Int

    init(_ text: String, count: Int) {
        self.text = text
        self.count = count
    }

    var body: some View {
        HStack(spacing: 8) {
            AgText(text, size: 12.5, weight: 700, color: Ag.muted, lh: 1.2, ls: 0.06)
            AgText("\(count)", size: 11.5, weight: 700, lh: 1.1, tnum: true)
                .padding(.horizontal, 6)
                .frame(minWidth: 20, minHeight: 20)
                .background(Capsule().fill(Ag.wash))
        }
        .padding(.horizontal, 4)
    }
}

/// An empty state row of the missions pane.
struct EmptyRow: View {
    let icon: String
    let title: String
    let sub: String

    init(_ icon: String, title: String, sub: String) {
        self.icon = icon
        self.title = title
        self.sub = sub
    }

    var body: some View {
        HStack(spacing: 12) {
            AgIcon(icon, size: 22, tint: Ag.accent)
            VStack(alignment: .leading, spacing: 0) {
                AgText(title, size: 14, weight: 700, lh: 1.45)
                AgText(sub, size: 13, color: Ag.muted, lh: 1.45)
            }
            Spacer(minLength: 0)
        }
        .padding(14)
        .frame(maxWidth: .infinity, alignment: .leading)
        .agPane(RoundedRectangle(cornerRadius: 20), fill: rgba(255, 255, 255, 0.03), tint: Ag.card.opacity(0.35))
        .overlay(RoundedRectangle(cornerRadius: 20).strokeBorder(Ag.line, lineWidth: 1))
    }
}

/// A line that starts with a few bold words in the ink colour and goes on in `color` (the `<b>` of the prototype's fine print).
struct Lead: View {
    let bold: String
    let rest: String
    var size: CGFloat = 13
    var color: Color = Ag.muted
    var lh: CGFloat = 1.5
    var boldColor: Color = Ag.ink

    init(_ bold: String, _ rest: String, size: CGFloat = 13, color: Color = Ag.muted, lh: CGFloat = 1.5, boldColor: Color = Ag.ink) {
        self.bold = bold
        self.rest = rest
        self.size = size
        self.color = color
        self.lh = lh
        self.boldColor = boldColor
    }

    var body: some View {
        var a = AttributedString(bold)
        a.foregroundColor = boldColor
        a.font = agFont(size, 700)
        return AgRich(a + AttributedString(rest), size: size, color: color, lh: lh)
    }
}
