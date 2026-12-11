import SwiftUI

// Sid's face: a lit sphere with a breathing halo, a spinning ring while it works, and the mark in the middle.
// Ported number for number from AgentOrb.kt. The motion helpers at the top are shared by the other component files.

/// A cubic-bezier easing: CSS `cubic-bezier(x1, y1, x2, y2)`, Compose `CubicBezierEasing`.
struct AgBezier {
    let x1: Double
    let y1: Double
    let x2: Double
    let y2: Double

    /// Compose's `EaseInOut`.
    static let easeInOut = AgBezier(x1: 0.42, y1: 0, x2: 0.58, y2: 1)
    /// Compose's `FastOutSlowInEasing`, the easing `tween(...)` has when none is given.
    static let fastOutSlowIn = AgBezier(x1: 0.4, y1: 0, x2: 0.2, y2: 1)

    /// The eased value for a linear progress `x` of 0...1.
    func at(_ x: Double) -> Double {
        if x <= 0 { return 0 }
        if x >= 1 { return 1 }
        var lo = 0.0
        var hi = 1.0
        var t = x
        for _ in 0..<32 {
            let bx = AgBezier.point(t, x1, x2)
            if abs(bx - x) < 1e-6 { break }
            if bx < x { lo = t } else { hi = t }
            t = (lo + hi) / 2
        }
        return AgBezier.point(t, y1, y2)
    }

    private static func point(_ t: Double, _ a: Double, _ b: Double) -> Double {
        let u = 1 - t
        return 3 * u * u * t * a + 3 * u * t * t * b + t * t * t
    }
}

/// `rememberInfiniteTransition` in its two shapes. `t` is a time in seconds, the same for every caller, so all loops of
/// one kind run in step.
enum AgLoop {
    /// 0...1 over `duration`, then again from 0 (`RepeatMode.Restart`, linear).
    static func restart(_ t: Double, _ duration: Double) -> Double {
        t.truncatingRemainder(dividingBy: duration) / duration
    }

    /// 0...1...0 (`RepeatMode.Reverse`): each way takes `duration`, the way back is the same curve run backwards.
    static func reverse(_ t: Double, _ duration: Double, _ curve: AgBezier = .easeInOut) -> Double {
        let p = t.truncatingRemainder(dividingBy: duration * 2) / duration
        return curve.at(p < 1 ? p : 2 - p)
    }
}

/// A filled circle as a path (`drawCircle`).
func agDisc(_ c: CGPoint, _ r: CGFloat) -> Path {
    Path(ellipseIn: CGRect(x: c.x - r, y: c.y - r, width: 2 * r, height: 2 * r))
}

/// Sid's face. `haloInset` is how far the halo reaches past the sphere (0.36 for the big ones, 0.30 for the small ones).
struct AgOrb: View {
    let size: CGFloat
    var state: AgOrbState = .idle
    var haloInset: CGFloat? = nil

    init(size: CGFloat, state: AgOrbState = .idle, haloInset: CGFloat? = nil) {
        self.size = size
        self.state = state
        self.haloInset = haloInset
    }

    private var needs: Bool { state == .needs }
    private var ringOn: Bool { state == .think || state == .run || state == .needs }

    var body: some View {
        Color.clear
            .frame(width: size, height: size)
            .overlay { stage }
            .overlay { SidMark(width: size * 0.30, tint: .white) }
    }

    /// The drawing is bigger than the orb: the halo and the glow reach past the sphere and are not clipped.
    private var stage: some View {
        let reach = size * 2.1 + 16
        return TimelineView(.animation) { tl in
            let t = tl.date.timeIntervalSinceReferenceDate
            ZStack {
                Canvas { ctx, sz in drawSphere(&ctx, sz, t) }
                Canvas { ctx, sz in drawRing(&ctx, sz, t) }
                    .opacity(ringOn ? 1 : 0)
                    .animation(.timingCurve(0.4, 0, 0.2, 1, duration: 0.3), value: ringOn)
            }
            .frame(width: reach, height: reach)
        }
        .allowsHitTesting(false)
    }

    private func drawSphere(_ ctx: inout GraphicsContext, _ sz: CGSize, _ t: Double) {
        let d = size
        let c = CGPoint(x: sz.width / 2, y: sz.height / 2)
        let breathe = 0.94 + 0.14 * AgLoop.reverse(t, needs ? 1.5 : 4.4)
        let pulse = 1 + 0.35 * AgLoop.reverse(t, 0.9)
        let listen = state == .listen
        let haloScale = listen ? pulse : breathe
        let haloAlpha = listen ? 1 - (pulse - 1) * 1.2 : 0.8 + (breathe - 0.94) / 0.14 * 0.2
        let bodyScale = listen ? 1 + (pulse - 1) * 0.2 : 1
        let c0: Color
        let c1: Color
        switch state {
        case .needs: c0 = rgba(255, 176, 32, 0.5); c1 = rgba(255, 176, 32, 0.16)
        case .done: c0 = rgba(47, 191, 126, 0.55); c1 = rgba(47, 191, 126, 0.16)
        default: c0 = rgba(83, 210, 240, 0.4); c1 = rgba(85, 132, 251, 0.17)
        }

        // the halo: radial-gradient(circle, c0 0, c1 46%, transparent 70%) in a box that reaches haloInset past the sphere
        let inset = haloInset ?? (size <= 36 ? 0.30 : 0.36)
        let box = d * (1 + 2 * inset)
        let haloStops: [Gradient.Stop] = [
            .init(color: c0, location: 0), .init(color: c1, location: 0.46),
            .init(color: .clear, location: 0.70), .init(color: .clear, location: 1),
        ]
        var halo = ctx
        halo.opacity = min(1, max(0, haloAlpha))
        halo.fill(agDisc(c, box / 2 * CGFloat(haloScale)), with: .radialGradient(Gradient(stops: haloStops), center: c, startRadius: 0, endRadius: hypot(box / 2, box / 2)))

        // the soft drop glow under the sphere
        let gc = CGPoint(x: c.x, y: c.y + d * 0.1)
        let gr = d * 0.5 + d * 0.36
        ctx.fill(agDisc(gc, gr), with: .radialGradient(Gradient(colors: [rgba(85, 132, 251, 0.5), .clear]), center: gc, startRadius: 0, endRadius: gr))

        // the lit body: radial-gradient(circle at 34% 28%, ...)
        let br = d / 2 * CGFloat(bodyScale)
        let bc = CGPoint(x: c.x - d / 2 + d * 0.34, y: c.y - d / 2 + d * 0.28)
        let bodyStops: [Gradient.Stop] = [
            .init(color: Color(hex: 0xD4E3FF), location: 0), .init(color: Color(hex: 0x86A8FF), location: 0.22),
            .init(color: Color(hex: 0x5584FB), location: 0.48), .init(color: Color(hex: 0x2B4CC8), location: 0.78),
            .init(color: Color(hex: 0x17297A), location: 1),
        ]
        ctx.fill(agDisc(c, br), with: .radialGradient(Gradient(stops: bodyStops), center: bc, startRadius: 0, endRadius: hypot(0.66 * d, 0.72 * d)))

        // the inner shade (bottom right) and the inner light (top left)
        let shadeStops: [Gradient.Stop] = [
            .init(color: .clear, location: 0), .init(color: .clear, location: 0.55), .init(color: rgba(10, 20, 70, 0.55), location: 1),
        ]
        ctx.fill(agDisc(c, br), with: .radialGradient(Gradient(stops: shadeStops), center: CGPoint(x: c.x - d * 0.08, y: c.y - d * 0.1), startRadius: 0, endRadius: d * 0.78))
        ctx.fill(agDisc(c, br), with: .radialGradient(Gradient(colors: [Color.white.opacity(0.42), .clear]), center: CGPoint(x: c.x - d * 0.2, y: c.y - d * 0.22), startRadius: 0, endRadius: d * 0.42))
    }

    /// The ring while it works: a sweep from the top, 2.6 wide, 5 outside the sphere.
    private func drawRing(_ ctx: inout GraphicsContext, _ sz: CGSize, _ t: Double) {
        let c = CGPoint(x: sz.width / 2, y: sz.height / 2)
        let spin = AgLoop.restart(t, needs ? 2.2 : 1.1) * 360
        let rr = size / 2 + 5 - 1.3
        let ring0 = needs ? Color(hex: 0xFFD27A) : Ag.glow
        let ring1 = needs ? Ag.amber : Ag.brand
        let stops: [Gradient.Stop] = [
            .init(color: .clear, location: 0), .init(color: .clear, location: 0.18),
            .init(color: ring0, location: 0.42), .init(color: ring1, location: 0.62),
            .init(color: .clear, location: 0.84), .init(color: .clear, location: 1),
        ]
        ctx.stroke(agDisc(c, rr), with: .conicGradient(Gradient(stops: stops), center: c, angle: .degrees(spin - 90)), style: StrokeStyle(lineWidth: 2.6))
    }
}
