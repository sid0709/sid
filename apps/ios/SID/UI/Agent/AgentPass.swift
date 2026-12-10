import SwiftUI

// The mission pass: a plan you can read at a glance (route, what it touches, how it runs), with a stub to slide
// (AgentPass.kt).

let WHEN_LABEL: [AgWhen: String] = [.now: "Now", .later: "Today 18:00", .daily: "Daily 08:30", .watch: "On change"]
let WHEN_DESC: [AgWhen: String] = [
    .now: "Starts now", .later: "Starts today at 18:00", .daily: "Starts every day at 08:30",
    .watch: "Checks once a day and tells you when it changes",
]
let WHERE_LABEL: [AgDev: String] = [.phone: "This phone", .mac: "Mac", .cloud: "Server"]
let WHERE_ICON: [AgDev: String] = [.phone: "phone", .mac: "desktop", .cloud: "cloud"]
let WHERE_HINT: [AgDev: String] = [
    .phone: "It may stop if the phone screen turns off",
    .mac: "Sid on your Mac carries on · the phone only gets requests to confirm",
    .cloud: "Runs on a server · fine if you turn the phone off",
]

/// The three amounts of freedom: label, icon and a line that tells what it means.
let LEASH: [(String, String, String)] = [
    ("Watch", "eye", "Stops after every step and shows you"),
    ("Ask first", "hand", "Always stops before anything that can't be undone"),
    ("Auto", "bolt", "Reads and fills in on its own"),
]

func ellipsize(_ t: String, max: Int = 11) -> String {
    t.count > max ? String(t.prefix(max - 1)) + "…" : t
}

/// The `.pc` chip: what the plan touches. `kind` 0 plain, 1 memory, 2 stops and asks, 3 cannot be undone.
struct PcChip: View {
    let text: String
    let icon: String
    var kind = 0
    var dim = false

    init(text: String, icon: String, kind: Int = 0, dim: Bool = false) {
        self.text = text
        self.icon = icon
        self.kind = kind
        self.dim = dim
    }

    var body: some View {
        let (bg, fg): (Color, Color) = {
            switch kind {
            case 1: return dim ? (rgba(255, 255, 255, 0.05), Color(hex: 0x7F8DAA)) : (rgba(85, 132, 251, 0.22), Color(hex: 0xB4C8FF))
            case 2: return (rgba(255, 176, 32, 0.16), Color(hex: 0xFFCB6E))
            case 3: return (rgba(255, 139, 123, 0.14), Color(hex: 0xFFA99C))
            default: return (rgba(255, 255, 255, 0.07), Color(hex: 0xCBD7F2))
            }
        }()
        HStack(spacing: 5) {
            AgIcon(icon, size: 14, tint: fg)
            AgText(text, size: 12, weight: 650, color: fg, lh: 1.2)
        }
        .padding(.horizontal, 10)
        .frame(height: 28)
        .background(RoundedRectangle(cornerRadius: 14).fill(bg))
    }
}

/// `widthIn(max = ...)`: as wide as its content, but not wider than `limit`.
private struct PassWidthCap: Layout {
    let limit: CGFloat

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        guard let s = subviews.first else { return .zero }
        return s.sizeThatFits(ProposedViewSize(width: min(proposal.width ?? limit, limit), height: proposal.height))
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        subviews.first?.place(at: bounds.origin, anchor: .topLeading, proposal: ProposedViewSize(width: bounds.width, height: bounds.height))
    }
}

/// The card's backdrop: a slanted gradient and a cool glow in the top right corner.
private struct PassBackdrop: View {
    /// The Android gradient runs to (260, 1100) in pixels, on a screen of density 2.625.
    private static let end = CGPoint(x: 260 / 2.625, y: 1100 / 2.625)

    var body: some View {
        Canvas { ctx, size in
            let base: [Gradient.Stop] = [
                .init(color: Color(hex: 0x192A57), location: 0), .init(color: Color(hex: 0x111B35), location: 0.5), .init(color: Color(hex: 0x0E1730), location: 1),
            ]
            ctx.fill(Path(CGRect(origin: .zero, size: size)), with: .linearGradient(Gradient(stops: base), startPoint: .zero, endPoint: PassBackdrop.end))
            let r: CGFloat = 110
            let c = CGPoint(x: size.width - 50, y: 40)
            let glow: [Gradient.Stop] = [.init(color: rgba(83, 210, 240, 0.16), location: 0), .init(color: .clear, location: 0.66), .init(color: .clear, location: 1)]
            ctx.fill(agDisc(c, r), with: .radialGradient(Gradient(stops: glow), center: c, startRadius: 0, endRadius: r * 1.414))
        }
    }
}

/// The perforation between the plan and the stub, with the two notches.
private struct PassPerforation: View {
    var body: some View {
        Color.clear
            .frame(height: 1)
            .overlay {
                Canvas { ctx, size in
                    let y = size.height / 2
                    var line = Path()
                    line.move(to: CGPoint(x: 0, y: y))
                    line.addLine(to: CGPoint(x: size.width, y: y))
                    ctx.stroke(line, with: .color(rgba(143, 173, 255, 0.3)), style: StrokeStyle(lineWidth: 1.6, dash: [4, 3]))
                    for x in [CGFloat(0), size.width] {
                        let c = CGPoint(x: x, y: y)
                        ctx.fill(agDisc(c, 10), with: .color(Color(hex: 0x070B16)))
                        ctx.stroke(agDisc(c, 10), with: .color(rgba(143, 173, 255, 0.18)), lineWidth: 1)
                    }
                }
                .frame(height: 21)
            }
            .padding(.top, 4)
    }
}

struct PassCard: View {
    let spec: AgPassSpec
    let onChange: (AgPassSpec) -> Void
    let onSet: () -> Void
    let onCancel: () -> Void
    let onSlide: () -> Void
    var onDragging: ((Bool) -> Void)? = nil

    init(spec: AgPassSpec, onChange: @escaping (AgPassSpec) -> Void, onSet: @escaping () -> Void, onCancel: @escaping () -> Void,
         onSlide: @escaping () -> Void, onDragging: ((Bool) -> Void)? = nil) {
        self.spec = spec
        self.onChange = onChange
        self.onSet = onSet
        self.onCancel = onCancel
        self.onSlide = onSlide
        self.onDragging = onDragging
    }

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 24)
        VStack(alignment: .leading, spacing: 10) {
            plan
            PassPerforation()
            stub
        }
        .padding(.top, 14)
        .padding(.bottom, 12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background { PassBackdrop() }
        .clipShape(shape)
        .overlay(shape.strokeBorder(rgba(143, 173, 255, 0.26), lineWidth: 1))
        .shadow(color: .black.opacity(0.35), radius: 7, y: 5)
    }

    private var plan: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(spacing: 0) {
                HStack(spacing: 6) {
                    AgIcon("flag", size: 14, tint: Color(hex: 0x8FB2FF))
                    AgText("MISSION PASS", size: 11, weight: 800, color: Color(hex: 0x8FB2FF), lh: 1.2, ls: 0.14)
                }
                Spacer(minLength: 0)
                PassWidthCap(limit: 230) { whenWherePill }
            }
            AgText(spec.title, size: 20, weight: 760, lh: 1.3, ls: -0.02)
            AgFlow(hSpacing: 4, vSpacing: 4) {
                AgText(spec.can, size: 13, color: Color(hex: 0xA8B8DC), lh: 1.5).agWrapFull()
                if !spec.params.isEmpty { TgTag(spec.params, kind: 1) }
            }
            RouteStrip(phases: spec.phases, step: { _ in .todo }, state: nil, plan: true)
            AgFlow(hSpacing: 6, vSpacing: 6) {
                PcChip(text: spec.site, icon: "globe")
                ForEach(Array(spec.mems.enumerated()), id: \.offset) { _, m in PcChip(text: m, icon: "net", kind: 1) }
                if spec.gates > 0 { PcChip(text: spec.gates == 1 ? "1 check" : "\(spec.gates) checks", icon: "hand", kind: 2) }
                if spec.lock { PcChip(text: "Can't be undone", icon: "lock", kind: 3) }
                PcChip(text: spec.eta, icon: "clock")
            }
            AgText("\(WHEN_DESC[spec.whenK] ?? "") · \(WHERE_HINT[spec.where_] ?? "")", size: 12, color: Color(hex: 0x8E9DBD), lh: 1.45)
        }
        .padding(.horizontal, 14)
    }

    /// "Now · This phone" with a chevron: opens the sheet where the time and the place are chosen.
    private var whenWherePill: some View {
        let ink = Color(hex: 0xDCE6FF)
        return HStack(spacing: 6) {
            AgIcon(WHERE_ICON[spec.where_] ?? "phone", size: 15, tint: ink)
            AgText("\(WHEN_LABEL[spec.whenK] ?? "") · \(WHERE_LABEL[spec.where_] ?? "")", size: 12.5, weight: 700, color: ink, lh: 1.2, maxLines: 1)
            AgIcon("chev-d", size: 13, tint: ink.opacity(0.7))
        }
        .padding(.leading, 10)
        .padding(.trailing, 9)
        .frame(height: 32)
        .agPane(RoundedRectangle(cornerRadius: 16), fill: Ag.white08, interactive: true)
        .agTap(onSet)
    }

    private var stub: some View {
        VStack(alignment: .leading, spacing: 10) {
            VStack(alignment: .leading, spacing: 6) {
                AgText("How much to hand over", size: 12, weight: 650, color: Ag.muted, lh: 1.3)
                Seg3(labels: LEASH.map { $0.0 }, selected: spec.leash, icons: LEASH.map { $0.1 }) { i in
                    var s = spec
                    s.leash = i
                    onChange(s)
                }
            }
            SlideConfirm(label: spec.whenK == .now ? "Slide to hand off" : (spec.whenK == .watch ? "Slide to start watching" : "Slide to schedule"), onDone: onSlide, onDragging: onDragging)
            AgText("Cancel", size: 13, weight: 650, color: Color(hex: 0x8E9DBD), lh: 1.2, align: .center)
                .padding(.horizontal, 18)
                .frame(height: 36)
                .agTap(onCancel)
                .frame(maxWidth: .infinity)
        }
        .padding(.horizontal, 14)
    }
}
