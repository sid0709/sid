import SwiftUI

/*
 * The connection map at full size. Swipe across a line to cut it; drag a dimmed star to the middle to connect it.
 * Taps on stars open their permission card (the constellation handles those itself).
 */

/// Where segment p1-p2 crosses segment p3-p4, or nil.
private func segHit(_ p1: CGPoint, _ p2: CGPoint, _ p3: CGPoint, _ p4: CGPoint) -> CGPoint? {
    let d = (p2.x - p1.x) * (p4.y - p3.y) - (p2.y - p1.y) * (p4.x - p3.x)
    if d == 0 { return nil }
    let t = ((p3.x - p1.x) * (p4.y - p3.y) - (p3.y - p1.y) * (p4.x - p3.x)) / d
    let u = ((p3.x - p1.x) * (p2.y - p1.y) - (p3.y - p1.y) * (p2.x - p1.x)) / d
    guard (0...1).contains(t), (0...1).contains(u) else { return nil }
    return CGPoint(x: p1.x + t * (p2.x - p1.x), y: p1.y + t * (p2.y - p1.y))
}

private func xrayDist(_ a: CGPoint, _ b: CGPoint) -> CGFloat { hypot(a.x - b.x, a.y - b.y) }

struct XrayOverlay: View {
    let st: AgentState
    let top: CGFloat
    let bottom: CGFloat

    init(st: AgentState, top: CGFloat, bottom: CGFloat) {
        self.st = st
        self.top = top
        self.bottom = bottom
    }

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 0) {
                HStack(spacing: 6) {
                    AgIcon("back", size: 18, tint: Ag.ink)
                    AgText("Back", size: 13.5, weight: 650, lh: 1.2)
                }
                .padding(.leading, 8)
                .padding(.trailing, 14)
                .frame(height: 40)
                .agPane(RoundedRectangle(cornerRadius: 20), fill: Ag.pill, interactive: true)
                .agTap { st.xray = false }
                AgText("Sid's connections", size: 16, weight: 700, lh: 1.3).frame(maxWidth: .infinity)
                Color.clear.frame(width: 90, height: 1)
            }
            .padding(.horizontal, 12)
            .padding(.top, top + 10)
            .padding(.bottom, 6)
            XrayHost(st: st)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .padding(.horizontal, 14)
                .padding(.vertical, 8)
            VStack(alignment: .leading, spacing: 3) {
                AgText("Swipe across a line to cut it, drag a star to the middle to connect it", size: 14.5, weight: 700, lh: 1.4)
                AgText(
                    "Swiping across a line cuts the connection, and dragging a dimmed star to the middle connects it. Tap a star to choose what Sid can do with it.",
                    size: 13, color: Ag.muted, lh: 1.5
                )
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 12)
            .frame(maxWidth: .infinity, alignment: .leading)
            .agPane(RoundedRectangle(cornerRadius: 18), fill: rgba(255, 255, 255, 0.06), tint: Ag.card.opacity(0.4))
            .padding(.horizontal, 14)
            .padding(.top, 6)
            .padding(.bottom, bottom + 18)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(rgba(4, 8, 18, 0.985))
        .contentShape(Rectangle())
    }
}

private struct XrayPop: Identifiable {
    let id: Int
    let at: CGPoint
}

/// The map. A touch that starts on a lit star or on the core is left to their taps; any other touch is a swipe (cuts
/// the lines it crosses) or, when it starts on a dimmed star, a pull of that star towards the middle.
private struct XrayHost: View {
    @ObservedObject var st: AgentState
    @State private var trail: [CGPoint] = []
    @State private var ghost: AgNode? = nil
    @State private var near = false
    @State private var fading = false
    @State private var fadeGen = 0
    @State private var lastId = 0
    @State private var pops: [XrayPop] = []

    // the touch that is going on
    @State private var live = false
    @State private var leave = false
    @State private var began = false
    @State private var prev = CGPoint.zero
    @State private var ghostHit: AgNode? = nil
    @GestureState private var touching = false

    var body: some View {
        GeometryReader { geo in
            let w = geo.size.width
            let h = geo.size.height
            ZStack(alignment: .topLeading) {
                Constellation(
                    nodes: st.nodes, mems: st.mems, hot: st.hot, cut: Set(st.cut), orb: st.orb, big: true,
                    onNode: { id in st.sheet = id == "mem" ? .memory : .node(id) }
                )
                .frame(width: w, height: h)
                ring.allowsHitTesting(false)
                line
                    .opacity(fading ? 0 : 1)
                    .animation(fading ? .timingCurve(0.4, 0, 0.2, 1, duration: 0.4) : .linear(duration: 0.001), value: fading)
                    .allowsHitTesting(false)
                ForEach(pops) { pop in
                    CutPop(at: pop.at) { pops.removeAll { $0.id == pop.id } }
                }
            }
            .frame(width: w, height: h)
            .contentShape(Rectangle())
            .simultaneousGesture(
                DragGesture(minimumDistance: 4, coordinateSpace: .local)
                    .updating($touching) { _, state, _ in state = true }
                    .onChanged { move($0, w, h) }
                    .onEnded { _ in finish() }
            )
            .onChange(of: touching) { _, now in if !now { finish() } }
        }
    }

    /// The ring that lights around Sid when a pulled star is close enough to connect.
    private var ring: some View {
        Canvas { ctx, size in
            guard near else { return }
            let c = CGPoint(x: size.width * 0.5, y: size.height * CORE_V)
            ctx.stroke(
                Path(ellipseIn: CGRect(x: c.x - 52, y: c.y - 52, width: 104, height: 104)),
                with: .color(Color(hex: 0x53D2F0).opacity(0.55)), lineWidth: 2.5
            )
        }
    }

    /// The finger's trail: a soft cyan glow under a white line.
    private var line: some View {
        Canvas { ctx, _ in
            guard trail.count > 1 else { return }
            var path = Path()
            path.move(to: trail[0])
            for p in trail.dropFirst() { path.addLine(to: p) }
            ctx.stroke(path, with: .color(Color(hex: 0x53D2F0).opacity(0.35)), style: StrokeStyle(lineWidth: 9, lineCap: .round, lineJoin: .round))
            ctx.stroke(path, with: .color(.white), style: StrokeStyle(lineWidth: 3, lineCap: .round, lineJoin: .round))
        }
    }

    private func move(_ v: DragGesture.Value, _ w: CGFloat, _ h: CGFloat) {
        let core = CGPoint(x: w * 0.5, y: h * CORE_V)
        if !live {
            // a new touch: decide by distance from where it came down
            live = true
            began = false
            let down = v.startLocation
            let nodes = st.nodes
            ghostHit = nodes.first { !$0.on && xrayDist(CGPoint(x: $0.u * w, y: $0.v * h), down) < 36 }
            let lit = nodes.contains { $0.on && xrayDist(CGPoint(x: $0.u * w, y: $0.v * h), down) < 34 } || xrayDist(core, down) < 50
            leave = lit && ghostHit == nil
            prev = down
        }
        if leave { return }
        let p = v.location
        if !began && xrayDist(p, v.startLocation) > 4 {
            began = true
            fadeGen += 1
            fading = false
            trail = [v.startLocation]
            ghost = ghostHit
        }
        guard began else { return }
        if let g = ghost {
            trail = [CGPoint(x: g.u * w, y: g.v * h), p]
            near = xrayDist(p, core) < 58
        } else {
            trail.append(p)
            for e in mapEdges(nodes: st.nodes, cut: Set(st.cut), w: w, h: h) {
                guard let hit = segHit(prev, p, e.a, e.b) else { continue }
                if let n = e.node { st.cutNode(n) } else if let l = e.link { st.cutLink(l) }
                lastId += 1
                pops.append(XrayPop(id: lastId, at: hit))
                break
            }
        }
        prev = p
    }

    private func finish() {
        guard live else { return }
        live = false
        if leave {
            leave = false
            return
        }
        if let g = ghost, near { st.connectNode(g.id) }
        near = false
        if began {
            began = false
            fading = true
            let gen = fadeGen
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.45) {
                if fadeGen == gen && fading {
                    trail = []
                    ghost = nil
                    fading = false
                }
            }
        }
    }
}

/// How far a pop is on its way: 0 at the start, 1 when it has faded (grows past full size, then settles and fades).
private struct PopLook: ViewModifier, Animatable {
    var v: Double

    var animatableData: Double {
        get { v }
        set { v = newValue }
    }

    func body(content: Content) -> some View {
        let scale = v < 0.4 ? 0.3 + (v / 0.4) * 0.85 : 1.15 - ((v - 0.4) / 0.6) * 0.15
        let alpha = v < 0.4 ? 1 : 1 - (v - 0.4) / 0.6
        return content.scaleEffect(scale).opacity(alpha)
    }
}

/// `.xr-cut`: a white disc with scissors that pops where a line was cut and fades.
private struct CutPop: View {
    let at: CGPoint
    let onDone: () -> Void
    @State private var progress = 0.0

    var body: some View {
        ZStack {
            Circle().fill(Color(hex: 0x53D2F0, opacity: 0.35))
            Circle().fill(Color.white).padding(3)
            AgIcon("scissors", size: 20, tint: Color(hex: 0x0B1226))
        }
        .frame(width: 40, height: 40)
        .modifier(PopLook(v: progress))
        .offset(x: at.x - 20, y: at.y - 20)
        .allowsHitTesting(false)
        .onAppear { withAnimation(.timingCurve(0.4, 0, 0.2, 1, duration: 0.7)) { progress = 1 } }
        .task {
            do { try await Task.sleep(nanoseconds: 700_000_000) } catch { return }
            onDone()
        }
    }
}
