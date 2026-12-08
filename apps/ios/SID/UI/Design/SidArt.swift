import SwiftUI

/// A hue from 0 to 359 that is always the same for the same text: the colour of a site's tile.
func siteHue(_ text: String) -> Double {
    var hash = 7
    for scalar in text.unicodeScalars { hash = (hash &* 31 &+ Int(scalar.value)) & 0x7fffffff }
    return Double(hash % 360)
}

/// The first letter or digit of `text`, upper case; "?" when there is none.
func favLetter(_ text: String) -> String {
    guard let ch = text.first(where: { $0.isLetter || $0.isNumber }) else { return "?" }
    return String(ch).uppercased()
}

/// A site's tile (the design's `.fav`): a rounded square in `hsl(hue 52% 40%)` with its first letter in white. With no
/// `host` it is the Sid mark on the wash colour, which is what a new tab has. The design's sizes: 34 / 10 / 15 in lists,
/// 18 / 6 / 10 small, 58 / 19 / 23 on the new tab page.
struct SiteFav: View {
    @Environment(\.sid) private var sid
    let host: String
    var label: String?
    var size: CGFloat = 34
    var radius: CGFloat = 10
    var fontSize: CGFloat = 15

    init(host: String, label: String? = nil, size: CGFloat = 34, radius: CGFloat = 10, fontSize: CGFloat = 15) {
        self.host = host
        self.label = label
        self.size = size
        self.radius = radius
        self.fontSize = fontSize
    }

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: radius, style: .continuous)
        ZStack {
            if host.isEmpty {
                shape.fill(sid.wash)
                SidMark(width: size * 0.55, tint: sid.brand)
            } else {
                shape.fill(hsl(siteHue(host), 0.52, 0.40))
                Text(favLetter((label ?? "").isEmpty ? host : label!))
                    .font(.system(size: fontSize, weight: .bold))
                    .foregroundColor(.white)
                    .lineLimit(1)
            }
        }
        .frame(width: size, height: size)
        .accessibilityHidden(true)
    }
}

/// The picture the design draws for a page that has none (`.w-img`): a slanting two-colour sky, hills, a pale sun. It
/// fills its parent; the colours come from `hue`.
struct SidArt: View {
    let hue: Double

    var body: some View {
        Canvas { ctx, sz in
            let w = sz.width, h = sz.height
            let top = hsl(hue, 0.72, 0.64)
            let bottom = hsl(hue + 46, 0.62, 0.38)
            // CSS `linear-gradient(135deg, ..)`: the line runs to the lower right, w * sin + h * cos long.
            let step = (w + h) * 0.70710678 / 2 * 0.70710678
            let c = CGPoint(x: w / 2, y: h / 2)
            ctx.fill(Path(CGRect(origin: .zero, size: sz)),
                     with: .linearGradient(Gradient(colors: [top, bottom]),
                                           startPoint: CGPoint(x: c.x - step, y: c.y - step),
                                           endPoint: CGPoint(x: c.x + step, y: c.y + step)))
            // Hills: a strip from -10% to 110% across, 46% tall, 2% below the bottom, darker at its foot.
            let left = -0.10 * w, strip = 1.20 * w
            let stripTop = 1.02 * h - 0.46 * h, stripH = 0.46 * h
            let corners: [(CGFloat, CGFloat)] = [(0, 0.60), (0.16, 0.30), (0.30, 0.52), (0.48, 0.14), (0.66, 0.48), (0.82, 0.26), (1, 0.54), (1, 1), (0, 1)]
            var hills = Path()
            for (i, p) in corners.enumerated() {
                let pt = CGPoint(x: left + p.0 * strip, y: stripTop + p.1 * stripH)
                if i == 0 { hills.move(to: pt) } else { hills.addLine(to: pt) }
            }
            hills.closeSubpath()
            ctx.fill(hills, with: .linearGradient(Gradient(colors: [Color.black.opacity(0), Color.black.opacity(0.34)]),
                                                  startPoint: CGPoint(x: 0, y: stripTop), endPoint: CGPoint(x: 0, y: stripTop + stripH)))
            let r = 0.10 * w
            ctx.fill(Path(ellipseIn: CGRect(x: 0.68 * w, y: 0.14 * h, width: 2 * r, height: 2 * r)), with: .color(Color.white.opacity(0.55)))
        }
    }
}
