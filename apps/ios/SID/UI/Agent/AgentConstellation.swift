import SwiftUI

// The constellation: Sid in the middle, what it is connected to around it (AgentConstellation.kt).

/// A line of the map: from the core to a star (`node` set) or between two stars (`link` set).
struct MapEdge {
    let id: String
    let a: CGPoint
    let b: CGPoint
    let node: String?
    let link: String?

    init(id: String, a: CGPoint, b: CGPoint, node: String? = nil, link: String? = nil) {
        self.id = id
        self.a = a
        self.b = b
        self.node = node
        self.link = link
    }
}

/// The core sits at this fraction of the map's height.
let CORE_V: CGFloat = 0.44

func mapEdges(nodes: [AgNode], cut: Set<String>, w: CGFloat, h: CGFloat) -> [MapEdge] {
    let c = CGPoint(x: w * 0.5, y: h * CORE_V)
    var out: [MapEdge] = []
    for n in nodes where n.on {
        out.append(MapEdge(id: "core-\(n.id)", a: c, b: CGPoint(x: n.u * w, y: n.v * h), node: n.id))
    }
    for (x, y) in AG_LINKS {
        guard let a = nodes.first(where: { $0.id == x }), let b = nodes.first(where: { $0.id == y }) else { continue }
        let key = "\(x)-\(y)"
        if a.on && b.on && !cut.contains(key) {
            out.append(MapEdge(id: "lk-\(key)", a: CGPoint(x: a.u * w, y: a.v * h), b: CGPoint(x: b.u * w, y: b.v * h), link: key))
        }
    }
    return out
}

// MARK: - placing the stars by fraction

private struct ConFracKey: LayoutValueKey {
    static let defaultValue: CGPoint? = nil
}

extension View {
    /// Where the centre of this child sits in the map: (u, v) as fractions of its width and height.
    fileprivate func conFrac(_ u: CGFloat, _ v: CGFloat) -> some View {
        layoutValue(key: ConFracKey.self, value: CGPoint(x: u, y: v))
    }
}

/// Puts each child so that its centre sits at (u, v) of the box, the way the prototype's translate(-50%, -50%) does.
/// Like the Compose version it snaps to whole pixels.
private struct ConFracLayout: Layout {
    let scale: CGFloat

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        CGSize(width: proposal.width ?? 320, height: proposal.height ?? 236)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        for s in subviews {
            guard let f = s[ConFracKey.self] else { continue }
            let sz = s.sizeThatFits(.unspecified)
            let x = ((f.x * bounds.width - sz.width / 2) * scale).rounded() / scale
            let y = ((f.y * bounds.height - sz.height / 2) * scale).rounded() / scale
            s.place(at: CGPoint(x: bounds.minX + x, y: bounds.minY + y), anchor: .topLeading, proposal: ProposedViewSize(sz))
        }
    }
}

// MARK: - the map

/// The constellation: Sid in the middle, what it is connected to around it. Stars that a running mission uses glow and
/// get a pulse travelling along their line; stars that are cut are dashed. `big` is the full-screen map (edit mode).
struct Constellation: View {
    let nodes: [AgNode]
    let mems: [AgMem]
    let hot: Set<String>
    let cut: Set<String>
    let orb: AgOrbState
    var big = false
    var fade: CGFloat = 0
    var onNode: (String) -> Void = { _ in }
    var onCore: () -> Void = {}

    @Environment(\.displayScale) private var displayScale

    init(nodes: [AgNode], mems: [AgMem], hot: Set<String>, cut: Set<String>, orb: AgOrbState, big: Bool = false, fade: CGFloat = 0,
         onNode: @escaping (String) -> Void = { _ in }, onCore: @escaping () -> Void = {}) {
        self.nodes = nodes
        self.mems = mems
        self.hot = hot
        self.cut = cut
        self.orb = orb
        self.big = big
        self.fade = fade
        self.onNode = onNode
        self.onCore = onCore
    }

    private func isHot(_ n: AgNode, _ memHot: Set<String>) -> Bool {
        n.on && (n.kind == .mem ? !memHot.isEmpty : hot.contains(n.id))
    }

    var body: some View {
        let memHot = Set(hot.filter { $0.hasPrefix("mem:") }.map { String($0.dropFirst(4)) })
        let anyHot = nodes.contains { isHot($0, memHot) }
        ZStack {
            TimelineView(.animation(paused: !anyHot)) { tl in
                let prog = AgLoop.restart(tl.date.timeIntervalSinceReferenceDate, 1.35)
                Canvas { ctx, size in drawLines(&ctx, size, prog, memHot) }
            }
            .opacity(1 - fade)
            .allowsHitTesting(false)
            ConFracLayout(scale: displayScale) {
                ForEach(nodes) { n in
                    ConNode(n: n, hot: isHot(n, memHot), big: big, mems: mems, memHot: memHot) { if fade < 0.5 { onNode(n.id) } }
                        .compositingGroup()
                        .opacity(1 - fade)
                        .conFrac(n.u, n.v)
                }
                AgOrb(size: big ? 84 : 62, state: orb)
                    .frame(width: big ? 96 : 70, height: big ? 96 : 70)
                    .agTap(scale: 0.96, onCore)
                    .conFrac(0.5, CORE_V)
            }
        }
    }

    private func drawLines(_ ctx: inout GraphicsContext, _ size: CGSize, _ prog: Double, _ memHot: Set<String>) {
        let w = size.width
        let h = size.height
        let c = CGPoint(x: w * 0.5, y: h * CORE_V)
        let thin: CGFloat = big ? 1.8 : 1.2
        func line(_ a: CGPoint, _ b: CGPoint) -> Path {
            var p = Path()
            p.move(to: a)
            p.addLine(to: b)
            return p
        }
        for n in nodes {
            let p = CGPoint(x: n.u * w, y: n.v * h)
            if !n.on {
                ctx.stroke(line(c, p), with: .color(rgba(143, 173, 255, 0.11)), style: StrokeStyle(lineWidth: thin, dash: [2, 6]))
            } else if isHot(n, memHot) {
                ctx.stroke(line(c, p), with: .color(rgba(83, 210, 240, 0.30)), style: StrokeStyle(lineWidth: 4.5, lineCap: .round))
                ctx.stroke(line(c, p), with: .color(rgba(83, 210, 240, 0.95)), style: StrokeStyle(lineWidth: 1.9, lineCap: .round))
            } else {
                ctx.stroke(line(c, p), with: .color(rgba(143, 173, 255, big ? 0.38 : 0.24)), style: StrokeStyle(lineWidth: thin))
            }
        }
        for (x, y) in AG_LINKS {
            guard let a = nodes.first(where: { $0.id == x }), let b = nodes.first(where: { $0.id == y }) else { continue }
            if !a.on || !b.on || cut.contains("\(x)-\(y)") { continue }
            let both = isHot(a, memHot) && isHot(b, memHot)
            let color = both ? rgba(83, 210, 240, 0.95) : rgba(143, 173, 255, big ? 0.38 : 0.14)
            ctx.stroke(line(CGPoint(x: a.u * w, y: a.v * h), CGPoint(x: b.u * w, y: b.v * h)), with: .color(color), style: StrokeStyle(lineWidth: both ? 1.9 : thin))
        }
        // a light travelling from the core to each star that is in use
        var i = 0
        for n in nodes where isHot(n, memHot) {
            let k = ((prog - Double(i) * 0.237).truncatingRemainder(dividingBy: 1) + 1).truncatingRemainder(dividingBy: 1)
            let a = k < 0.18 ? k / 0.18 : (k > 0.8 ? (1 - k) / 0.2 : 1)
            let p = CGPoint(x: c.x + (n.u * w - c.x) * CGFloat(k), y: c.y + (n.v * h - c.y) * CGFloat(k))
            var g = ctx
            g.opacity = a
            g.fill(agDisc(p, 10), with: .radialGradient(Gradient(colors: [rgba(83, 210, 240, 0.9), .clear]), center: p, startRadius: 0, endRadius: 10))
            g.fill(agDisc(p, 3.5), with: .color(Color(hex: 0xA8EBFF)))
            i += 1
        }
    }
}

// MARK: - one star

private struct ConNode: View {
    let n: AgNode
    let hot: Bool
    let big: Bool
    let mems: [AgMem]
    let memHot: Set<String>
    let onClick: () -> Void

    var body: some View {
        VStack(spacing: 3) {
            disc
            AgText(n.name, size: big ? 12.5 : 11, weight: hot ? 700 : 400, color: hot ? Ag.ink : Ag.muted.opacity(n.on ? 1 : 0.6), lh: 1.45, maxLines: 1)
        }
        .frame(width: big ? 72 : 64)
        .agTap(scale: 0.92, onClick)
    }

    private var fill: AnyShapeStyle {
        if !n.on { return AnyShapeStyle(Color.clear) }
        if hot { return AnyShapeStyle(mix(Ag.brand, Ag.wash, 0.34)) }
        switch n.kind {
        case .web: return AnyShapeStyle(LinearGradient(colors: [mix(Ag.brand, Ag.wash, 0.30), Ag.wash], startPoint: .topLeading, endPoint: .bottomTrailing))
        case .mem: return AnyShapeStyle(Color.clear)
        default: return AnyShapeStyle(Ag.wash)
        }
    }

    private var disc: some View {
        let skill = n.kind == .skill
        let box: CGFloat = skill ? (big ? 46 : 40) : (big ? 52 : 44)
        let shape = RoundedRectangle(cornerRadius: skill ? 14 : box / 2)
        let ring: Color = hot ? Ag.glow : (!n.on ? rgba(143, 173, 255, 0.3) : Ag.line)
        return ZStack { inside }
            .frame(width: box, height: box)
            .background(shape.fill(fill))
            .overlay(shape.strokeBorder(ring, lineWidth: hot ? 2 : 1))
            .clipShape(shape)
            .background {
                if hot {
                    Circle()
                        .fill(RadialGradient(colors: [rgba(83, 210, 240, 0.55), .clear], center: .center, startRadius: 0, endRadius: box * 0.95))
                        .frame(width: box * 1.9, height: box * 1.9)
                }
            }
            .compositingGroup()
            .opacity(n.on ? 1 : 0.75)
    }

    @ViewBuilder private var inside: some View {
        if n.kind == .mem {
            // the memories ring the number, one dot each; the ones a mission is using glow
            ForEach(Array(mems.enumerated()), id: \.offset) { i, m in
                let a = Double(i * 72 - 90) * .pi / 180
                memDot(m).offset(x: 19 * CGFloat(cos(a)), y: 19 * CGFloat(sin(a)))
            }
            AgText("\(mems.filter { $0.on }.count)", size: 13, weight: 800, color: Ag.accent, lh: 1, tnum: true)
        } else {
            AgIcon(n.icon, size: big ? 24 : 21, tint: hot ? .white : (!n.on ? Ag.muted : Ag.accent))
        }
    }

    @ViewBuilder private func memDot(_ m: AgMem) -> some View {
        if memHot.contains(m.id) {
            ZStack {
                Circle()
                    .fill(RadialGradient(colors: [rgba(83, 210, 240, 0.9), .clear], center: .center, startRadius: 0, endRadius: 9))
                    .frame(width: 18, height: 18)
                Circle().fill(Ag.glow)
            }
            .frame(width: 7, height: 7)
        } else if m.on {
            Circle().fill(Ag.accent).frame(width: 7, height: 7)
        } else {
            Circle().strokeBorder(Ag.muted, lineWidth: 1.4).frame(width: 7, height: 7).opacity(0.6)
        }
    }
}
