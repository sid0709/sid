import SwiftUI

// The sheets that explain: the first run, the gesture guide, the three modes of a tab.

// MARK: - first run

private struct EyeOpt {
    let title: String
    let sub: String
    let icon: String
}

private let EYE = [
    EyeOpt(title: "All agent tabs", sub: "Recommended · speaks up first when it can help", icon: "eye"),
    EyeOpt(title: "Ask for each site", sub: "Asks permission on a site you visit for the first time", icon: "lock"),
    EyeOpt(title: "Only when I call", sub: "Never speaks up first", icon: "hand"),
]

/// One line of text with a small icon: the three things the first run says, the rows of a mode card.
private struct InfoLine {
    let icon: String
    let title: String
    let text: String
}

private let INTRO = [
    InfoLine(icon: "eye", title: "Eyes", text: "Sees the tabs in this mode. Never sees private tabs."),
    InfoLine(icon: "net", title: "Memory", text: "Remembers only what you allow. You can edit or forget it anytime."),
    InfoLine(icon: "hand", title: "Hands", text: "Takes on missions and does them for you. Always asks before anything that can't be undone."),
]

struct IntroSheet: View {
    @ObservedObject var st: AgentState

    init(st: AgentState) { self.st = st }

    var body: some View {
        AgOrb(size: 84, state: .idle)
            .frame(maxWidth: .infinity)
            .padding(.top, 16)
            .padding(.bottom, 10)
        AgText("Sid helps with this mode's tabs", size: 22, weight: 700, lh: 1.3, ls: -0.02, align: .center)
            .frame(maxWidth: .infinity)
        VStack(alignment: .leading, spacing: 10) {
            ForEach(INTRO, id: \.title) { line in
                HStack(alignment: .top, spacing: 12) {
                    AgIcon(line.icon, size: 22, tint: Ag.accent).padding(.top, 2)
                    VStack(alignment: .leading, spacing: 0) {
                        AgText(line.title, size: 15, weight: 700, lh: 1.4)
                        AgText(line.text, size: 14, color: Ag.softText, lh: 1.5)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
            }
        }
        ShGroup(title: "How far can Sid's eyes see?") {
            VStack(alignment: .leading, spacing: 8) {
                ForEach(Array(EYE.enumerated()), id: \.offset) { i, o in
                    Rad(icon: o.icon, title: o.title, sub: o.sub, on: st.eye == i, onClick: { st.eye = i })
                }
            }
        }
        Fine(icon: "lock", text: "You can change this later in Settings.")
        NcBtns { NcBtn(label: "Get started", onClick: { st.sheet = nil }, kind: .primary) }
    }
}

// MARK: - gesture guide

private struct GestureOpt {
    let title: String
    let text: String
    let kind: Int
}

private let GESTURES = [
    GestureOpt(title: "Tap", text: "Choose or open", kind: 0),
    GestureOpt(title: "Press and hold", text: "More options · on the Sid button it opens a menu, on a paragraph it selects, on a link it previews", kind: 1),
    GestureOpt(title: "Drag to the orb", text: "Hand over · drop a to-do's handle on the orb to hand it over", kind: 2),
    GestureOpt(title: "Slide all the way", text: "Confirm · for things that are hard to undo, like handing off and approving", kind: 3),
    GestureOpt(title: "Swipe across", text: "Cut · swipe across a line on the connection map to cut it", kind: 4),
]

struct HelpSheet: View {
    var body: some View {
        ShTitle(title: "Gesture guide", sub: "Sid has only five gestures, and each means the same everywhere.")
        VStack(alignment: .leading, spacing: 8) {
            ForEach(GESTURES, id: \.title) { g in
                HStack(spacing: 14) {
                    GestureGlyph(kind: g.kind)
                    VStack(alignment: .leading, spacing: 0) {
                        AgText(g.title, size: 15, weight: 700, lh: 1.4)
                        AgText(g.text, size: 13, color: Ag.softText, lh: 1.45)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
                .padding(.horizontal, 14)
                .padding(.vertical, 12)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(RoundedRectangle(cornerRadius: 18).fill(Ag.wash))
            }
        }
        Fine(icon: "hand", text: "If dragging is hard, turn on “Buttons instead of sliding” in Settings. Every gesture has a button.")
    }
}

private extension GraphicsContext {
    func disc(_ at: CGPoint, _ r: CGFloat, _ color: Color) {
        fill(Path(ellipseIn: CGRect(x: at.x - r, y: at.y - r, width: r * 2, height: r * 2)), with: .color(color))
    }
}

/// `.hg`: a 56pt tile with a small drawing of the gesture.
private struct GestureGlyph: View {
    let kind: Int

    var body: some View {
        Canvas { ctx, size in
            let c = CGPoint(x: size.width / 2, y: size.height / 2)
            let acc = Ag.accent
            let soft = rgba(143, 173, 255, 0.25)
            switch kind {
            case 0:
                ctx.disc(c, 19, rgba(143, 173, 255, 0.12))
                ctx.disc(c, 13, soft)
                ctx.disc(c, 7, acc)
            case 1:
                ctx.disc(c, 13, soft)
                ctx.disc(c, 8, acc)
                ctx.stroke(
                    Path(ellipseIn: CGRect(x: c.x - 19, y: c.y - 19, width: 38, height: 38)),
                    with: .color(rgba(143, 173, 255, 0.6)), style: StrokeStyle(lineWidth: 2, lineCap: .butt, dash: [4, 3])
                )
            case 2:
                let a = CGPoint(x: c.x - 13, y: c.y - 11)
                let ang = 38.0 * Double.pi / 180
                let b = CGPoint(x: a.x + 28 * CGFloat(cos(ang)), y: a.y + 28 * CGFloat(sin(ang)))
                var line = Path()
                line.move(to: a)
                line.addLine(to: b)
                ctx.stroke(
                    line, with: .linearGradient(Gradient(colors: [rgba(143, 173, 255, 0.1), acc]), startPoint: a, endPoint: b),
                    style: StrokeStyle(lineWidth: 2, lineCap: .round)
                )
                ctx.disc(a, 4.5, acc)
                let o = CGPoint(x: c.x + 10.5, y: c.y + 10.5)
                let ball = Gradient(stops: [
                    .init(color: Color(hex: 0xD4E3FF), location: 0), .init(color: Color(hex: 0x5584FB), location: 0.6),
                    .init(color: Color(hex: 0x17297A), location: 1),
                ])
                ctx.fill(
                    Path(ellipseIn: CGRect(x: o.x - 7, y: o.y - 7, width: 14, height: 14)),
                    with: .radialGradient(ball, center: CGPoint(x: o.x - 2, y: o.y - 2.5), startRadius: 0, endRadius: 9)
                )
            case 3:
                let left = c.x - 19
                ctx.fill(Path(roundedRect: CGRect(x: left, y: c.y - 7, width: 38, height: 14), cornerRadius: 7), with: .color(soft))
                ctx.disc(CGPoint(x: left + 7, y: c.y), 6, acc)
                let x0 = left + 19
                let y0 = c.y - 7 + 2
                func pt(_ fx: CGFloat, _ fy: CGFloat) -> CGPoint { CGPoint(x: x0 + 14 * fx, y: y0 + 10 * fy) }
                var arrow = Path()
                arrow.move(to: pt(0, 0.28))
                for (fx, fy) in [(0.58, 0.28), (0.58, 0.0), (1.0, 0.5), (0.58, 1.0), (0.58, 0.72), (0.0, 0.72)] {
                    arrow.addLine(to: pt(CGFloat(fx), CGFloat(fy)))
                }
                arrow.closeSubpath()
                ctx.fill(
                    arrow,
                    with: .linearGradient(
                        Gradient(colors: [Color.clear, rgba(143, 173, 255, 0.8)]),
                        startPoint: CGPoint(x: left + 19, y: c.y), endPoint: CGPoint(x: left + 33, y: c.y)
                    )
                )
            default:
                let ang = -24.0 * Double.pi / 180
                let d = CGPoint(x: 18 * CGFloat(cos(ang)), y: 18 * CGFloat(sin(ang)))
                var cut = Path()
                cut.move(to: CGPoint(x: c.x - d.x, y: c.y - d.y))
                cut.addLine(to: CGPoint(x: c.x + d.x, y: c.y + d.y))
                ctx.stroke(cut, with: .color(rgba(143, 173, 255, 0.5)), style: StrokeStyle(lineWidth: 2, lineCap: .round))
                var g = ctx
                g.translateBy(x: c.x, y: c.y)
                g.rotate(by: .degrees(24))
                g.translateBy(x: -c.x, y: -c.y)
                g.fill(Path(roundedRect: CGRect(x: c.x - 3.5, y: c.y - 16, width: 7, height: 32), cornerRadius: 3.5), with: .color(rgba(83, 210, 240, 0.5)))
                g.fill(Path(roundedRect: CGRect(x: c.x - 1.5, y: c.y - 15, width: 3, height: 30), cornerRadius: 1.5), with: .color(.white))
            }
        }
        .frame(width: 56, height: 56)
        .background(RoundedRectangle(cornerRadius: 16).fill(rgba(255, 255, 255, 0.05)))
        .clipShape(RoundedRectangle(cornerRadius: 16))
    }
}

// MARK: - the three modes

struct ModesSheet: View {
    @ObservedObject var st: AgentState

    init(st: AgentState) { self.st = st }

    private var lead: AttributedString {
        func bold(_ s: String) -> AttributedString {
            var a = AttributedString(s)
            a.font = agFont(14, 700)
            a.foregroundColor = Ag.ink
            return a
        }
        return AttributedString("A mode decides ") + bold("what Sid sees") + AttributedString(", ") + bold("what it remembers")
            + AttributedString(" and ") + bold("what it can do")
            + AttributedString(". Every tab shows it with its screen colour and the eye mark.")
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            AgText("Three modes for a tab", size: 21, weight: 700, lh: 1.3, ls: -0.02)
            AgRich(lead, size: 14, color: Ag.muted, lh: 1.55)
        }
        .padding(.top, 2)
        VStack(spacing: 10) {
            ModeCard(
                icon: "grid", name: "Regular", cur: false, agent: false,
                rows: [
                    InfoLine(icon: "eye", title: "Look", text: "Reads this page only when you call"),
                    InfoLine(icon: "net", title: "Remember", text: "Doesn't save anything"),
                    InfoLine(icon: "hand", title: "Do", text: "Answers your questions, and asks first when you hand something over"),
                ]
            ) {
                Circle()
                    .fill(LinearGradient(colors: [Color(hex: 0xC9D3E6), Color(hex: 0x8FA0BF)], startPoint: .topLeading, endPoint: .bottomTrailing))
                    .frame(width: 10, height: 10)
            }
            ModeCard(
                icon: "mask", name: "Private", cur: false, agent: false, iconTint: Color(hex: 0x8C74F0),
                rows: [
                    InfoLine(icon: "eye-off", title: "Look", text: "Can't see"),
                    InfoLine(icon: "net", title: "Remember", text: "Leaves nothing behind"),
                    InfoLine(icon: "hand", title: "Do", text: "Can't do anything"),
                ]
            ) {
                Circle().fill(Color(hex: 0x8C74F0)).agShadow(rgba(140, 116, 240, 0.6), blur: 6).frame(width: 10, height: 10)
            }
            ModeCard(
                icon: "sid", name: "Agent", cur: true, agent: true,
                rows: [
                    InfoLine(icon: "eye", title: "Look", text: "Always sees this mode's tabs"),
                    InfoLine(icon: "net", title: "Remember", text: "Only what you allow"),
                    InfoLine(icon: "hand", title: "Do", text: "Takes on missions for you. Asks first before anything that can't be undone"),
                ]
            ) {
                Circle().fill(Ag.glow).agShadow(Ag.glow, blur: 9).frame(width: 10, height: 10)
            }
        }
        NcBtns { NcBtn(label: "Got it", onClick: { st.sheet = nil }) }
    }
}

private struct ModeCard<Mark: View>: View {
    let icon: String
    let name: String
    let cur: Bool
    let agent: Bool
    var iconTint: Color = Ag.accent
    let rows: [InfoLine]
    let mark: () -> Mark

    init(icon: String, name: String, cur: Bool, agent: Bool, iconTint: Color = Ag.accent, rows: [InfoLine], @ViewBuilder mark: @escaping () -> Mark) {
        self.icon = icon
        self.name = name
        self.cur = cur
        self.agent = agent
        self.iconTint = iconTint
        self.rows = rows
        self.mark = mark
    }

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 20)
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 8) {
                mark()
                if icon == "sid" { SidMark(width: 16, tint: iconTint) } else { AgIcon(icon, size: 20, tint: iconTint) }
                AgText(name, size: 16, weight: 700, lh: 1.3)
                if cur {
                    Spacer(minLength: 0)
                    AgText("Now", size: 11.5, weight: 760, color: Ag.accent, lh: 1.1)
                        .padding(.horizontal, 9)
                        .frame(height: 22)
                        .background(RoundedRectangle(cornerRadius: 10).fill(rgba(85, 132, 251, 0.16)))
                }
            }
            .padding(.bottom, 4)
            ForEach(rows, id: \.title) { row in
                HStack(alignment: .top, spacing: 10) {
                    AgIcon(row.icon, size: 17, tint: Ag.muted).padding(.top, 2)
                    VStack(alignment: .leading, spacing: 0) {
                        AgText(row.title, size: 12, weight: 700, color: Ag.ink, lh: 1.3, ls: 0.04)
                        AgText(row.text, size: 13.5, color: Ag.muted, lh: 1.45)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
                .padding(.vertical, 6)
            }
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(shape.fill(LinearGradient(
            colors: agent ? [mix(Ag.brand, Ag.wash, 0.16), Ag.wash] : [Ag.wash, Ag.wash],
            startPoint: .topLeading, endPoint: .bottomTrailing
        )))
        .overlay(shape.strokeBorder(cur ? Ag.brand : Ag.line, lineWidth: cur ? 2 : 1))
    }
}
