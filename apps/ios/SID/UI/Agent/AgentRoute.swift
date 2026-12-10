import SwiftUI

// The route (a row of stops on a line) and the slide to confirm (AgentRoute.kt).

/// How one stop on the route is drawn.
private enum RouteStopKind { case todo, done, cur, needs, paused, stop }

/// The route: a row of stops joined by a line, with the stop that is "now" glowing and the line before it flowing.
/// `plan` is a route that has not started. A stop with flag "g" is a diamond (it stops and asks), "l" shows a lock.
struct RouteStrip: View {
    let phases: [AgPhase]
    let step: (Int) -> AgStep
    let state: AgMState?
    var plan = false

    init(phases: [AgPhase], step: @escaping (Int) -> AgStep, state: AgMState?, plan: Bool = false) {
        self.phases = phases
        self.step = step
        self.state = state
        self.plan = plan
    }

    private func kinds() -> [RouteStopKind] {
        let bad = state == .error || state == .blocked
        let fin = state == .done
        func steps(_ p: AgPhase) -> [Int] { p.a <= p.b ? Array(p.a...p.b) : [] }
        let doing = phases.firstIndex(where: { p in steps(p).contains(where: { step($0) == .doing }) })
        let open = phases.firstIndex(where: { p in steps(p).contains(where: { step($0) != .done }) })
        let cur = doing ?? open ?? -1
        return phases.enumerated().map { i, p in
            let done = !plan && steps(p).allSatisfy { step($0) == .done }
            let live = !plan && !fin && !bad && i == cur && (state == .running || state == .needs || state == .paused)
            if done { return .done }
            if bad && i == cur { return .stop }
            if live && state == .needs { return .needs }
            if live && state == .paused { return .paused }
            if live { return .cur }
            return .todo
        }
    }

    private func labelColor(_ k: RouteStopKind) -> Color {
        switch k {
        case .stop: return Color(hex: 0xFFB9AE)
        case .cur, .needs: return .white
        default: return Ag.muted
        }
    }

    var body: some View {
        let ks = kinds()
        let hasCur = ks.contains(.cur)
        let allDone = state == .done
        HStack(alignment: .top, spacing: 0) {
            ForEach(Array(phases.enumerated()), id: \.offset) { i, p in
                let k = ks[i]
                VStack(spacing: 6) {
                    RouteStop(kind: k, flag: p.flag)
                    AgText(p.k, size: 11.5, weight: (k == .cur || k == .needs || k == .stop) ? 700 : 400, color: labelColor(k), lh: 1.2, align: .center)
                }
                .frame(maxWidth: .infinity)
            }
        }
        // the line sits behind the stops, from the centre of one to the centre of the next
        .background {
            TimelineView(.animation(paused: !hasCur)) { tl in
                let off = AgLoop.restart(tl.date.timeIntervalSinceReferenceDate, 1.1)
                Canvas { ctx, size in drawLine(&ctx, size, ks, allDone, off) }
            }
        }
        .padding(.horizontal, 2)
        .padding(.top, 4)
    }

    private func drawLine(_ ctx: inout GraphicsContext, _ size: CGSize, _ ks: [RouteStopKind], _ allDone: Bool, _ off: Double) {
        guard phases.count > 1 else { return }
        let cw = size.width / CGFloat(phases.count)
        let y: CGFloat = 11
        for i in 1..<phases.count {
            let x1 = cw * (CGFloat(i) + 0.5)
            let x0 = x1 - cw
            let k = ks[i]
            let a = CGPoint(x: x0, y: y)
            let b = CGPoint(x: x1, y: y)
            var seg = Path()
            seg.move(to: a)
            seg.addLine(to: b)
            let shading: GraphicsContext.Shading
            if allDone || k == .done || k == .needs || k == .paused {
                shading = .linearGradient(Gradient(colors: [Ag.glow, Ag.brand]), startPoint: a, endPoint: b)
            } else if k == .cur {
                shading = .linearGradient(Gradient(stops: RouteStrip.flowStops(off)), startPoint: a, endPoint: b)
            } else if k == .stop {
                shading = .linearGradient(Gradient(colors: [Ag.brand, Ag.coral]), startPoint: a, endPoint: b)
            } else {
                shading = .color(rgba(143, 173, 255, 0.22))
            }
            ctx.stroke(seg, with: shading, style: StrokeStyle(lineWidth: 2.5, lineCap: .round))
        }
    }

    /// The line before the current stop is a repeating Brand - Glow - Brand gradient two columns long that slides by
    /// 2 columns per cycle; a segment is one column, so it shows half a period starting at phase `off`.
    private static func flowStops(_ off: Double) -> [Gradient.Stop] {
        func colour(_ p: Double) -> Color { p <= 0.5 ? mix(Ag.glow, Ag.brand, p / 0.5) : mix(Ag.brand, Ag.glow, (p - 0.5) / 0.5) }
        var stops: [Gradient.Stop] = [.init(color: colour(off), location: 0)]
        for kink in [0.5, 1.0] {
            let u = (kink - off) / 0.5
            if u > 0 && u < 1 { stops.append(.init(color: colour(kink.truncatingRemainder(dividingBy: 1)), location: CGFloat(u))) }
        }
        stops.append(.init(color: colour((off + 0.5).truncatingRemainder(dividingBy: 1)), location: 1))
        return stops
    }
}

/// One stop: a 22pt disc (a diamond for a stop that asks) with its glyph, ring and glow.
private struct RouteStop: View {
    let kind: RouteStopKind
    let flag: Character

    var body: some View {
        if kind == .cur {
            TimelineView(.animation) { tl in
                node(scale: 1 + 0.14 * AgLoop.reverse(tl.date.timeIntervalSinceReferenceDate, 1.4, .fastOutSlowIn))
            }
        } else {
            node(scale: 1)
        }
    }

    private func node(scale: Double) -> some View {
        let gate = flag == "g"
        let lock = flag == "l"
        let diamond = gate && kind != .done
        let rot: Double = diamond ? 45 : 0
        let glow = kind == .cur || kind == .needs
        let ringColor: Color? = {
            switch kind {
            case .done: return nil
            case .cur: return Ag.glow
            case .needs: return Ag.amber
            case .paused: return Ag.muted
            case .stop: return Ag.coral
            case .todo: return gate ? rgba(255, 176, 32, 0.7) : (lock ? rgba(255, 139, 123, 0.6) : rgba(143, 173, 255, 0.4))
            }
        }()
        let ringW: CGFloat = (kind == .cur || kind == .needs || kind == .paused || kind == .stop) ? 2.5 : 2
        let fill: AnyShapeStyle
        switch kind {
        case .done: fill = AnyShapeStyle(LinearGradient(colors: [Ag.brand, Ag.glow], startPoint: .topLeading, endPoint: .bottomTrailing))
        case .needs: fill = AnyShapeStyle(Color(hex: 0x3A2A06))
        case .stop: fill = AnyShapeStyle(Color(hex: 0x3A1210))
        default: fill = AnyShapeStyle(Color(hex: 0x0C1428))
        }
        let glyphColor: Color
        if kind == .done { glyphColor = .white }
        else if kind == .needs { glyphColor = Color(hex: 0xFFC766) }
        else if kind == .stop { glyphColor = Color(hex: 0xFF9D8F) }
        else if gate { glyphColor = Ag.amber }
        else if lock { glyphColor = Color(hex: 0xFF9D8F) }
        else { glyphColor = .white }
        let glyph: String? = kind == .done ? "check" : (kind == .stop ? "x" : (gate ? "hand" : (lock ? "lock" : nil)))
        let shape = RoundedRectangle(cornerRadius: diamond ? 7 : 11)
        let glowColor = kind == .needs ? rgba(255, 176, 32, 0.8) : rgba(83, 210, 240, 0.85)
        return ZStack {
            shape.fill(fill)
            if let ringColor { shape.strokeBorder(ringColor, lineWidth: ringW) }
            if let glyph { AgIcon(glyph, size: 12, tint: glyphColor, stroke: 2.6).rotationEffect(.degrees(-rot)) }
        }
        .frame(width: 22, height: 22)
        .background {
            if glow {
                Circle().fill(RadialGradient(colors: [glowColor, .clear], center: .center, startRadius: 0, endRadius: 18)).frame(width: 36, height: 36)
            }
        }
        .rotationEffect(.degrees(rot))
        .scaleEffect(CGFloat(scale))
    }
}

/// Slide to confirm: the thumb must reach the end (86%) to count, so it is hard to trigger by accident and easy with a
/// thumb. In the demo, finishing only shows `onDone` and then springs back after a moment. `onDragging` tells the pager
/// to hold still while the thumb is held.
struct SlideConfirm: View {
    let label: String
    let onDone: () -> Void
    var onDragging: ((Bool) -> Void)? = nil

    init(label: String, onDone: @escaping () -> Void, onDragging: ((Bool) -> Void)? = nil) {
        self.label = label
        self.onDone = onDone
        self.onDragging = onDragging
    }

    @State private var x: CGFloat = 0
    @State private var done = false
    @State private var origin: CGFloat? = nil
    @GestureState private var dragging = false

    var body: some View {
        GeometryReader { geo in
            let maxPx = max(0, geo.size.width - 56)
            let p = maxPx > 0 ? min(1, max(0, x / maxPx)) : 0
            let shape = RoundedRectangle(cornerRadius: 28)
            let fillColors: [Color] = done ? [rgba(47, 191, 126, 0.2), rgba(47, 191, 126, 0.75)] : [rgba(85, 132, 251, 0.15), rgba(85, 132, 251, 0.7)]
            ZStack(alignment: .topLeading) {
                shape.fill(done ? rgba(47, 191, 126, 0.25) : rgba(85, 132, 251, 0.16))
                // the part of the track the thumb has covered
                shape.fill(LinearGradient(colors: fillColors, startPoint: .leading, endPoint: .trailing))
                    .frame(width: max(0, x + 56), height: 56)
                AgText(label, size: 15, weight: 740, color: Color(hex: 0xCFE0FF), lh: 1.2, ls: 0.01)
                    .opacity(min(1, max(0, 1 - p * 1.4)))
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .padding(.leading, 48)
                thumb(maxPx)
            }
            .frame(width: geo.size.width, height: 56)
            .coordinateSpace(.named("agSlide"))
            .clipShape(shape)
            .overlay(shape.strokeBorder(done ? rgba(47, 191, 126, 0.6) : rgba(143, 173, 255, 0.34), lineWidth: 1))
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(label)
            .accessibilityAddTraits(.isButton)
            .accessibilityAction {
                if !done {
                    done = true
                    x = maxPx
                }
            }
            .onChange(of: dragging) { _, now in
                if !now { release(maxPx) }   // a drag that was cancelled instead of ended
            }
            .task(id: done) {
                guard done else { return }
                onDone()
                try? await Task.sleep(nanoseconds: 1_200_000_000)
                if Task.isCancelled { return }
                done = false
                x = 0
            }
        }
        .frame(height: 56)
    }

    private func thumb(_ maxPx: CGFloat) -> some View {
        let colors: [Color] = done ? [Color(hex: 0x8CF0C0), Ag.mint] : [Color(hex: 0xA9C0FF), Ag.brand]
        return ZStack {
            thumbFill(colors)
            AgIcon(done ? "check" : "arrow-r", size: 22, tint: .white, stroke: 2.2)
        }
        .frame(width: 48, height: 48)
        // the bead of glass has its own shadow
        .shadow(color: SidGlassSystem.isLiquid ? Color.clear : rgba(85, 132, 251, 0.6), radius: 4, y: 3)
        .contentShape(Circle())
        .gesture(drag(maxPx), including: done ? .none : .all)
        .padding(4)
        .offset(x: x)
    }

    /// The thumb's disc: the gradient before iOS 26, a bead of tinted glass on iOS 26 that gives under the finger.
    @ViewBuilder private func thumbFill(_ colors: [Color]) -> some View {
        if SidGlassSystem.isLiquid {
            Color.clear.agGlassOnly(Circle(), tint: (done ? Ag.mint : Ag.brand).opacity(0.85), interactive: true)
        } else {
            Circle().fill(LinearGradient(colors: colors, startPoint: .topLeading, endPoint: .bottomTrailing))
        }
    }

    private func drag(_ maxPx: CGFloat) -> some Gesture {
        DragGesture(minimumDistance: 4, coordinateSpace: .named("agSlide"))
            .updating($dragging) { _, state, _ in state = true }
            .onChanged { v in
                if origin == nil {
                    // the drag starts here: the pager is told right away, before it has made up its mind
                    origin = x
                    onDragging?(true)
                }
                x = min(maxPx, max(0, (origin ?? x) + v.translation.width))
            }
            .onEnded { _ in release(maxPx) }
    }

    /// The finger lets go (or the drag is cancelled): far enough counts, otherwise the thumb springs back.
    private func release(_ maxPx: CGFloat) {
        guard origin != nil else { return }
        origin = nil
        onDragging?(false)
        guard !done else { return }
        if x > maxPx * 0.86 {
            done = true
            withAnimation(.timingCurve(0.4, 0, 0.2, 1, duration: 0.12)) { x = maxPx }
        } else {
            withAnimation(.agSpring(0.45)) { x = 0 }
        }
    }
}
