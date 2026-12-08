import SwiftUI

// The night sky of the home (AgentSky.kt). The stars come from the same seeded generator as the prototype, so the same
// 48 + 26 stars sit in the same places on a 390 x 844 tile; larger screens repeat the tile.

private struct SkyStar {
    let x: CGFloat
    let y: CGFloat
    let r: CGFloat
    let a: CGFloat
}

/// mulberry32 with 32-bit wrapping arithmetic, bit for bit the generator of the prototype and of the Android version.
private struct Mulberry32 {
    var s: UInt32

    mutating func next() -> Float {
        s = s &+ 0x6D2B79F5
        var t = (s ^ (s >> 15)) &* (1 | s)
        t = (t &+ (t ^ (t >> 7)) &* (61 | t)) ^ t
        return Float(Double(t ^ (t >> 14)) / 4294967296.0)
    }
}

/// Seed 20261208: the first layer has 48 stars, the second (the one that twinkles) 26.
private let SKY: (a: [SkyStar], b: [SkyStar]) = {
    var rng = Mulberry32(s: 20261208)
    func layer(_ n: Int) -> [SkyStar] {
        var list: [SkyStar] = []
        for _ in 0..<n {
            let x = rng.next() * 390
            let y = rng.next() * 844
            let r: Float = 0.4 + rng.next() * 0.8
            let a: Float = 0.25 + rng.next() * 0.65
            list.append(SkyStar(x: CGFloat(x), y: CGFloat(y), r: CGFloat(r), a: CGFloat(a)))
        }
        return list
    }
    let a = layer(48)
    let b = layer(26)
    return (a, b)
}()

/// `shift` is the pager position (-1...1 around the Sid pane) in points, so the sky drifts a little as the panes slide.
/// It fills its parent.
struct AgSky: View {
    let shift: CGFloat

    init(shift: CGFloat) {
        self.shift = shift
    }

    var body: some View {
        ZStack {
            // the glows and the steady stars only change when the panes slide
            Canvas { ctx, size in
                drawGlows(&ctx, size)
                drawStars(&ctx, size, SKY.a, alpha: 0.9, ox: 0, oy: 0)
            }
            // the second layer twinkles: 1 -> .2 and back over 2.5 s each way
            TimelineView(.animation) { tl in
                let tw = 1 - 0.8 * AgLoop.reverse(tl.date.timeIntervalSinceReferenceDate, 2.5)
                Canvas { ctx, size in
                    drawStars(&ctx, size, SKY.b, alpha: CGFloat(tw), ox: 130, oy: 260)
                }
            }
        }
        .allowsHitTesting(false)
    }

    /// radial-gradient(560px 380px at 50% -2%, rgba(85,132,251,.36), transparent 68%) and its two companions.
    private func glow(_ ctx: inout GraphicsContext, _ cx: CGFloat, _ cy: CGFloat, _ rx: CGFloat, _ ry: CGFloat, _ c: Color, _ stop: CGFloat) {
        let r = max(rx, ry)
        let center = CGPoint(x: cx, y: cy)
        let stops: [Gradient.Stop] = [.init(color: c, location: 0), .init(color: .clear, location: stop), .init(color: .clear, location: 1)]
        ctx.fill(agDisc(center, r), with: .radialGradient(Gradient(stops: stops), center: center, startRadius: 0, endRadius: r))
    }

    private func drawGlows(_ ctx: inout GraphicsContext, _ size: CGSize) {
        let w = size.width
        let h = size.height
        glow(&ctx, w * 0.5 + shift, -h * 0.02, 560, 380, rgba(85, 132, 251, 0.36), 0.68)
        glow(&ctx, w + shift, h * 0.62, 420, 320, rgba(83, 210, 240, 0.10), 0.70)
        glow(&ctx, 0 + shift, h, 460, 340, rgba(122, 92, 255, 0.13), 0.70)
    }

    /// A star layer repeating every 390 x 844.
    private func drawStars(_ ctx: inout GraphicsContext, _ size: CGSize, _ list: [SkyStar], alpha: CGFloat, ox: CGFloat, oy: CGFloat) {
        let w = size.width
        let h = size.height
        let tileW: CGFloat = 390
        let tileH: CGFloat = 844
        let cols = Int((w / tileW).rounded(.down)) + 2
        let rows = Int((h / tileH).rounded(.down)) + 2
        for i in -1..<cols {
            for j in -1..<rows {
                for st in list {
                    let x = CGFloat(i) * tileW + st.x + ox + shift
                    let y = CGFloat(j) * tileH + st.y + oy
                    if x < -4 || x > w + 4 || y < -4 || y > h + 4 { continue }
                    ctx.fill(agDisc(CGPoint(x: x, y: y), st.r), with: .color(Color.white.opacity(Double(st.a * alpha))))
                }
            }
        }
    }
}
