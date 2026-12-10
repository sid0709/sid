import SwiftUI

// The line icons of the agent mode and the Sid mark. Both are SVG path data (the same strings the Android version
// uses), drawn as SwiftUI paths: 24 x 24 units, stroke 1.8, round caps.

/// A small SVG path-data parser: M L H V C S Q T A Z, absolute and relative.
enum SVGPath {
    private static var cache: [String: Path] = [:]

    static func parse(_ d: String) -> Path {
        if let hit = cache[d] { return hit }
        let p = build(d)
        cache[d] = p
        return p
    }

    private static func build(_ d: String) -> Path {
        var path = Path()
        let chars = Array(d.unicodeScalars)
        var i = 0
        var cmd: Character = " "
        var cur = CGPoint.zero
        var start = CGPoint.zero
        var lastC: CGPoint? = nil   // last cubic control point, for S
        var lastQ: CGPoint? = nil   // last quad control point, for T

        func skipSep() {
            while i < chars.count, chars[i] == " " || chars[i] == "," || chars[i] == "\n" || chars[i] == "\t" { i += 1 }
        }
        func number() -> CGFloat? {
            skipSep()
            guard i < chars.count else { return nil }
            var s = ""
            if chars[i] == "-" || chars[i] == "+" { s.unicodeScalars.append(chars[i]); i += 1 }
            var dot = false
            while i < chars.count {
                let c = chars[i]
                if c.value >= 48 && c.value <= 57 { s.unicodeScalars.append(c); i += 1 }
                else if c == "." && !dot { dot = true; s.unicodeScalars.append(c); i += 1 }
                else if (c == "e" || c == "E"), i + 1 < chars.count, chars[i + 1] == "-" || chars[i + 1] == "+" || (chars[i + 1].value >= 48 && chars[i + 1].value <= 57) {
                    s.unicodeScalars.append(c); i += 1
                    if chars[i] == "-" || chars[i] == "+" { s.unicodeScalars.append(chars[i]); i += 1 }
                } else { break }
            }
            return Double(s).map { CGFloat($0) }
        }
        func flag() -> Bool? {
            skipSep()
            guard i < chars.count, chars[i] == "0" || chars[i] == "1" else { return nil }
            defer { i += 1 }
            return chars[i] == "1"
        }
        func hasNumber() -> Bool {
            skipSep()
            guard i < chars.count else { return false }
            let c = chars[i]
            return (c.value >= 48 && c.value <= 57) || c == "-" || c == "+" || c == "."
        }

        while i < chars.count {
            skipSep()
            guard i < chars.count else { break }
            let c = Character(chars[i])
            if c.isLetter { cmd = c; i += 1 }
            let rel = cmd.isLowercase
            switch cmd {
            case "M", "m":
                guard let x = number(), let y = number() else { return path }
                cur = rel ? CGPoint(x: cur.x + x, y: cur.y + y) : CGPoint(x: x, y: y)
                start = cur
                path.move(to: cur)
                cmd = rel ? "l" : "L"
                lastC = nil; lastQ = nil
            case "L", "l":
                guard let x = number(), let y = number() else { return path }
                cur = rel ? CGPoint(x: cur.x + x, y: cur.y + y) : CGPoint(x: x, y: y)
                path.addLine(to: cur)
                lastC = nil; lastQ = nil
            case "H", "h":
                guard let x = number() else { return path }
                cur = CGPoint(x: rel ? cur.x + x : x, y: cur.y)
                path.addLine(to: cur)
                lastC = nil; lastQ = nil
            case "V", "v":
                guard let y = number() else { return path }
                cur = CGPoint(x: cur.x, y: rel ? cur.y + y : y)
                path.addLine(to: cur)
                lastC = nil; lastQ = nil
            case "C", "c":
                guard let x1 = number(), let y1 = number(), let x2 = number(), let y2 = number(), let x = number(), let y = number() else { return path }
                let o = rel ? cur : .zero
                let c1 = CGPoint(x: o.x + x1, y: o.y + y1), c2 = CGPoint(x: o.x + x2, y: o.y + y2), e = CGPoint(x: o.x + x, y: o.y + y)
                path.addCurve(to: e, control1: c1, control2: c2)
                lastC = c2; lastQ = nil; cur = e
            case "S", "s":
                guard let x2 = number(), let y2 = number(), let x = number(), let y = number() else { return path }
                let o = rel ? cur : .zero
                let c1 = lastC.map { CGPoint(x: 2 * cur.x - $0.x, y: 2 * cur.y - $0.y) } ?? cur
                let c2 = CGPoint(x: o.x + x2, y: o.y + y2), e = CGPoint(x: o.x + x, y: o.y + y)
                path.addCurve(to: e, control1: c1, control2: c2)
                lastC = c2; lastQ = nil; cur = e
            case "Q", "q":
                guard let x1 = number(), let y1 = number(), let x = number(), let y = number() else { return path }
                let o = rel ? cur : .zero
                let q = CGPoint(x: o.x + x1, y: o.y + y1), e = CGPoint(x: o.x + x, y: o.y + y)
                path.addQuadCurve(to: e, control: q)
                lastQ = q; lastC = nil; cur = e
            case "T", "t":
                guard let x = number(), let y = number() else { return path }
                let o = rel ? cur : .zero
                let q = lastQ.map { CGPoint(x: 2 * cur.x - $0.x, y: 2 * cur.y - $0.y) } ?? cur
                let e = CGPoint(x: o.x + x, y: o.y + y)
                path.addQuadCurve(to: e, control: q)
                lastQ = q; lastC = nil; cur = e
            case "A", "a":
                guard let rx = number(), let ry = number(), let rot = number(), let large = flag(), let sweep = flag(), let x = number(), let y = number() else { return path }
                let e = rel ? CGPoint(x: cur.x + x, y: cur.y + y) : CGPoint(x: x, y: y)
                addArc(&path, from: cur, rx: rx, ry: ry, rotation: rot, large: large, sweep: sweep, to: e)
                cur = e
                lastC = nil; lastQ = nil
            case "Z", "z":
                path.closeSubpath()
                cur = start
                lastC = nil; lastQ = nil
                if !hasNumber() { continue }
            default:
                return path
            }
            // implicit repeat of the same command while numbers follow
            if cmd != "Z" && cmd != "z" && !hasNumber() { skipSep() }
        }
        return path
    }

    /// An SVG elliptical arc as cubic Béziers (the endpoint-to-centre conversion of the SVG spec).
    private static func addArc(_ path: inout Path, from p0: CGPoint, rx rxIn: CGFloat, ry ryIn: CGFloat, rotation: CGFloat, large: Bool, sweep: Bool, to p1: CGPoint) {
        var rx = abs(rxIn), ry = abs(ryIn)
        if rx == 0 || ry == 0 || p0 == p1 { path.addLine(to: p1); return }
        let phi = rotation * .pi / 180
        let cosPhi = cos(phi), sinPhi = sin(phi)
        let dx = (p0.x - p1.x) / 2, dy = (p0.y - p1.y) / 2
        let x1p = cosPhi * dx + sinPhi * dy
        let y1p = -sinPhi * dx + cosPhi * dy
        let lambda = (x1p * x1p) / (rx * rx) + (y1p * y1p) / (ry * ry)
        if lambda > 1 { let s = lambda.squareRoot(); rx *= s; ry *= s }
        let sign: CGFloat = (large == sweep) ? -1 : 1
        let num = rx * rx * ry * ry - rx * rx * y1p * y1p - ry * ry * x1p * x1p
        let den = rx * rx * y1p * y1p + ry * ry * x1p * x1p
        let coef = sign * max(0, num / den).squareRoot()
        let cxp = coef * (rx * y1p / ry)
        let cyp = coef * -(ry * x1p / rx)
        let cx = cosPhi * cxp - sinPhi * cyp + (p0.x + p1.x) / 2
        let cy = sinPhi * cxp + cosPhi * cyp + (p0.y + p1.y) / 2
        func ang(_ ux: CGFloat, _ uy: CGFloat, _ vx: CGFloat, _ vy: CGFloat) -> CGFloat { atan2(ux * vy - uy * vx, ux * vx + uy * vy) }
        let theta1 = ang(1, 0, (x1p - cxp) / rx, (y1p - cyp) / ry)
        var delta = ang((x1p - cxp) / rx, (y1p - cyp) / ry, (-x1p - cxp) / rx, (-y1p - cyp) / ry)
        if !sweep && delta > 0 { delta -= 2 * .pi } else if sweep && delta < 0 { delta += 2 * .pi }
        let segs = max(1, Int((abs(delta) / (.pi / 2) - 1e-9).rounded(.up)))
        let step = delta / CGFloat(segs)
        let k = 4.0 / 3.0 * tan(step / 4)
        func pt(_ x: CGFloat, _ y: CGFloat) -> CGPoint {
            CGPoint(x: cx + rx * x * cosPhi - ry * y * sinPhi, y: cy + rx * x * sinPhi + ry * y * cosPhi)
        }
        var th = theta1
        for _ in 0..<segs {
            let c1 = cos(th), s1 = sin(th), c2 = cos(th + step), s2 = sin(th + step)
            path.addCurve(to: pt(c2, s2), control1: pt(c1 - k * s1, s1 + k * c1), control2: pt(c2 + k * s2, s2 - k * c2))
            th += step
        }
    }
}

func circ(_ cx: Double, _ cy: Double, _ r: Double) -> String { "M\(cx - r) \(cy)a\(r) \(r) 0 1 0 \(2 * r) 0a\(r) \(r) 0 1 0 \(-2 * r) 0z" }
func rr(_ x: Double, _ y: Double, _ w: Double, _ h: Double, _ r: Double) -> String {
    "M\(x + r) \(y)H\(x + w - r)a\(r) \(r) 0 0 1 \(r) \(r) V\(y + h - r)a\(r) \(r) 0 0 1 -\(r) \(r) H\(x + r)a\(r) \(r) 0 0 1 -\(r) -\(r) V\(y + r)a\(r) \(r) 0 0 1 \(r) -\(r) z"
}

struct IconSpec {
    let paths: [String]
    var fill = false
    var widths: [Int: CGFloat] = [:]
}

let ICONS: [String: IconSpec] = [
    "back": IconSpec(paths: ["M15 5l-7 7 7 7"]),
    "fwd": IconSpec(paths: ["M9 5l7 7-7 7"]),
    "plus": IconSpec(paths: ["M12 5v14M5 12h14"]),
    "x": IconSpec(paths: ["M6 6l12 12M18 6L6 18"]),
    "search": IconSpec(paths: [circ(11, 11, 6.5), "M16 16l4.5 4.5"]),
    "lock": IconSpec(paths: [rr(5.5, 10.5, 13, 9.5, 2.5), "M8.5 10.5V8a3.5 3.5 0 0 1 7 0v2.5"]),
    "warn": IconSpec(paths: ["M12 4.5l8.5 14.5h-17z", "M12 10v4M12 16.8v.2"]),
    "shield": IconSpec(paths: ["M12 3.5l7 2.6v5.4c0 4.3-2.8 7.4-7 9-4.2-1.6-7-4.7-7-9V6.1z", "M8.8 12l2.2 2.2 4.2-4.4"]),
    "reload": IconSpec(paths: ["M19.5 12a7.5 7.5 0 1 1-2.2-5.3", "M19.5 4.5v4h-4"]),
    "clock": IconSpec(paths: [circ(12, 12, 8), "M12 7.5V12l3 2"]),
    "check": IconSpec(paths: ["M5 12.5l4.5 4.5L19 7.5"]),
    "trash": IconSpec(paths: ["M5 7.5h14M9.5 7.5V5h5v2.5M7 7.5l.8 11.5h8.4L17 7.5M10.5 11v5M13.5 11v5"]),
    "lasso": IconSpec(paths: ["M20.00 10.00L19.81 11.18L19.29 12.26M17.25 14.15L16.18 14.69L15.05 15.08M12.29 15.50L11.08 15.46L9.90 15.31M7.25 14.42L6.23 13.81L5.32 13.03M4.04 10.58L4.05 9.39L4.42 8.25M6.25 6.17L7.29 5.56L8.39 5.09M11.12 4.53L12.33 4.50L13.52 4.60M16.21 5.32L17.28 5.87L18.25 6.57M19.82 8.85L20.00 10.03L20.00 10.00M9.2 15c.5 2.7-.5 4.2-2.7 4.8"]),
    "copy": IconSpec(paths: [rr(8.5, 8.5, 11, 11, 2.5), "M15.5 8.5V6.5a2 2 0 0 0-2-2h-7a2 2 0 0 0-2 2v7a2 2 0 0 0 2 2h2"]),
    "link": IconSpec(paths: ["M10.2 13.8a3.6 3.6 0 0 0 5.1 0l3-3a3.6 3.6 0 0 0-5.1-5.1l-1 1", "M13.8 10.2a3.6 3.6 0 0 0-5.1 0l-3 3a3.6 3.6 0 0 0 5.1 5.1l1-1"]),
    "ext": IconSpec(paths: ["M13.5 4.5h6v6M19.5 4.5l-8 8M17.5 14v4a1.5 1.5 0 0 1-1.5 1.5H6A1.5 1.5 0 0 1 4.5 18V8A1.5 1.5 0 0 1 6 6.5h4"]),
    "globe": IconSpec(paths: [circ(12, 12, 8.5), "M3.5 12h17M12 3.5c2.4 2.4 3.5 5.2 3.5 8.5s-1.1 6.1-3.5 8.5C9.6 18.1 8.5 15.3 8.5 12S9.6 5.9 12 3.5z"]),
    "undo": IconSpec(paths: ["M8.5 6.5l-4 4 4 4", "M5 10.5h9.5a4.5 4.5 0 0 1 0 9H11"]),
    "file": IconSpec(paths: ["M7 3.5h6.5L18 8v11a1.5 1.5 0 0 1-1.5 1.5h-9A1.5 1.5 0 0 1 6 19V5a1.5 1.5 0 0 1 1-1.5z", "M13.5 3.5V8H18"]),
    "wifi-off": IconSpec(paths: ["M3 9.5a14 14 0 0 1 4-2.4M21 9.5a14 14 0 0 0-5-2.8M6.5 13a9 9 0 0 1 3-1.7M17.5 13a9 9 0 0 0-3-1.7M9.5 16.3a4.5 4.5 0 0 1 5 0", "M12 19.6v.1M4 4l16 16"]),
    "hand": IconSpec(paths: ["M8 12V6.5a1.5 1.5 0 0 1 3 0V11M11 10V5a1.5 1.5 0 0 1 3 0v6M14 10V6.5a1.5 1.5 0 0 1 3 0V13a6 6 0 0 1-6 6h-.5a5 5 0 0 1-4-2L4.5 13.5a1.5 1.5 0 0 1 2.4-1.8L8 13"]),
    "grid": IconSpec(paths: [rr(4.5, 4.5, 6, 6, 1.6), rr(13.5, 4.5, 6, 6, 1.6), rr(4.5, 13.5, 6, 6, 1.6), rr(13.5, 13.5, 6, 6, 1.6)]),
    "bolt": IconSpec(paths: ["M13 3.5L5.5 13.5H11l-1 7 8-10.5h-5.5z"]),
    "mic": IconSpec(paths: [rr(9, 3.5, 6, 11, 3), "M5.5 11.5a6.5 6.5 0 0 0 13 0M12 18v3"]),
    "send": IconSpec(paths: ["M12 19V5M6.5 10.5L12 5l5.5 5.5"]),
    "stop": IconSpec(paths: [rr(7, 7, 10, 10, 2.5)], fill: true),
    "pause": IconSpec(paths: ["M9 6v12M15 6v12"]),
    "play": IconSpec(paths: ["M8 5.5v13l10-6.5z"], fill: true),
    "reader": IconSpec(paths: [rr(4.5, 4, 15, 16, 2.5), "M8 9h8M8 12.5h8M8 16h5"]),
    "desktop": IconSpec(paths: [rr(3.5, 5, 17, 11, 2), "M9 20h6M12 16v4"]),
    "mask": IconSpec(paths: ["M6.5 11l1.8-6h7.4l1.8 6", "M3.5 11h17", circ(8, 16, 2.3), circ(16, 16, 2.3), "M10.3 15.6h3.4"]),
    "chev": IconSpec(paths: ["M9.5 6l6 6-6 6"]),
    "chev-d": IconSpec(paths: ["M6 9.5l6 6 6-6"]),
    "chev-u": IconSpec(paths: ["M6 14.5l6-6 6 6"]),
    "eye": IconSpec(paths: ["M2.8 12S6 6 12 6s9.2 6 9.2 6-3.2 6-9.2 6S2.8 12 2.8 12z", circ(12, 12, 2.7)]),
    "eye-off": IconSpec(paths: ["M3.2 12.5S6.3 7 12 7c1.1 0 2.1.2 3 .5M20.6 11.6S17.8 17 12 17c-1.1 0-2.1-.2-3-.5", "M4 4l16 16", "M9.7 10a2.7 2.7 0 0 0 3.6 3.6"]),
    "mail": IconSpec(paths: [rr(3.5, 5.5, 17, 13, 2.8), "M4.2 7.6L12 13.2l7.8-5.6"]),
    "cal": IconSpec(paths: [rr(4, 5.5, 16, 14.5, 3.2), "M4 10.2h16M8.5 3.5v3.6M15.5 3.5v3.6", "M8.6 14h.01M12 14h.01M15.4 14h.01M8.6 17h.01M12 17h.01"], widths: [2: 2.4]),
    "note": IconSpec(paths: ["M7 3.5h7.5L19 8v11a1.6 1.6 0 0 1-1.6 1.5H7A1.6 1.6 0 0 1 5.5 19V5A1.6 1.6 0 0 1 7 3.5z", "M9 11.5h6M9 15h4"]),
    "pin": IconSpec(paths: ["M12 20.6s6-5.2 6-10.2a6 6 0 0 0-12 0c0 5 6 10.2 6 10.2z", circ(12, 10.4, 2.3)]),
    "cloud": IconSpec(paths: ["M7.2 18.5a4 4 0 0 1-.5-7.97 5.6 5.6 0 0 1 10.7 1.4A3.3 3.3 0 0 1 17 18.5z"]),
    "net": IconSpec(paths: [circ(7.5, 8.5, 2.4), circ(16.8, 7.5, 2.1), circ(12, 16.8, 2.7), "M9.6 9.8l1.3 4.5M15.5 9.4l-2.3 5.3M9.9 8.3l4.8-.6"]),
    "route": IconSpec(paths: [circ(6.5, 6.5, 2.3), circ(17.5, 17.5, 2.3), "M8.8 6.5H14a3 3 0 0 1 0 6h-4a3 3 0 0 0 0 6h5.2"]),
    "sun": IconSpec(paths: [circ(12, 12, 3.8), "M12 3.5v2.2M12 18.3v2.2M3.5 12h2.2M18.3 12h2.2M6 6l1.5 1.5M16.5 16.5L18 18M18 6l-1.5 1.5M7.5 16.5L6 18"]),
    "phone": IconSpec(paths: [rr(7, 3.5, 10, 17, 2.6), "M10.5 17.5h3"]),
    "scissors": IconSpec(paths: [circ(6.8, 7, 2.4), circ(6.8, 17, 2.4), "M8.8 8.6L19.5 17M8.8 15.4L19.5 7"]),
    "scale": IconSpec(paths: ["M12 4v16M6 20h12M5 7.5h14", "M7.5 7.5L4.5 13.5a3 3 0 0 0 6 0z", "M16.5 7.5l-3 6a3 3 0 0 0 6 0z"]),
    "grip": IconSpec(paths: [circ(9, 6.5, 1.6), circ(15, 6.5, 1.6), circ(9, 12, 1.6), circ(15, 12, 1.6), circ(9, 17.5, 1.6), circ(15, 17.5, 1.6)], fill: true),
    "arrow-r": IconSpec(paths: ["M5 12h13.5M13 6.3l5.7 5.7-5.7 5.7"]),
    "flag": IconSpec(paths: ["M6 20.5V4.5M6 5h11l-2.2 3.6L17 12.2H6"]),
    "sliders": IconSpec(paths: ["M4 7h9M17 7h3M4 17h3M11 17h9", circ(15, 7, 2), circ(9, 17, 2)]),
]

/// A line icon by name (see the table above). 24 x 24 units drawn at [size], in [tint].
struct AgIcon: View {
    let name: String
    var size: CGFloat = 24
    var tint: Color = Ag.ink
    var stroke: CGFloat = 1.8

    init(_ name: String, size: CGFloat = 24, tint: Color = Ag.ink, stroke: CGFloat = 1.8) {
        self.name = name
        self.size = size
        self.tint = tint
        self.stroke = stroke
    }

    var body: some View {
        let spec = ICONS[name] ?? ICONS["x"]!
        Canvas { ctx, sz in
            let k = sz.width / 24
            for (i, d) in spec.paths.enumerated() {
                let p = SVGPath.parse(d).applying(CGAffineTransform(scaleX: k, y: k))
                if spec.fill {
                    ctx.fill(p, with: .color(tint))
                } else {
                    ctx.stroke(p, with: .color(tint), style: StrokeStyle(lineWidth: (spec.widths[i] ?? stroke) * k, lineCap: .round, lineJoin: .round))
                }
            }
        }
        .frame(width: size, height: size)
        .accessibilityHidden(true)
    }
}

private let SID_MARK_PATH = "M47.21 2.45C47.87 3.12 48.42 3.93 48.81 4.78C49.33 5.91 49.58 7.14 49.55 8.38C49.45 12.66 45.85 15.28 43.05 18C37.16 23.73 31.24 29.43 25.4 35.2C21.2 39.36 17.53 42.4 17.7 48.88C17.93 57.63 27.43 63.38 35.13 58.94C38.69 56.88 44.6 49.36 47.96 47.78C51.75 46.01 56.59 47.63 57.96 51.73C58.78 54.16 58.11 56.81 56.54 58.78C55.9 59.59 55.11 60.28 54.39 61.02C53.19 62.25 51.98 63.48 50.78 64.71C48.24 67.33 44.17 71.84 41.38 73.81C34.44 78.72 26.01 79.44 18.16 76.36C15.14 75.18 12.36 73.4 9.92 71.26C0.05 62.61 -2.84 48.21 3.04 36.45C4.23 34.05 5.67 31.79 7.37 29.73C9.22 27.5 11.8 25.14 13.89 23.08C17.06 19.96 20.24 16.83 23.43 13.73C26.27 10.96 29.07 8.16 31.92 5.4C33.46 3.91 34.93 2.15 36.84 1.12C40.18 -0.68 44.49 -0.3 47.21 2.45ZM35.35 97.55C34.69 96.88 34.14 96.07 33.75 95.22C33.23 94.09 32.98 92.86 33.01 91.62C33.11 87.34 36.71 84.72 39.51 82C45.4 76.27 51.32 70.57 57.16 64.8C61.36 60.64 65.03 57.6 64.86 51.12C64.63 42.37 55.13 36.62 47.43 41.06C43.87 43.12 37.96 50.64 34.6 52.22C30.81 53.99 25.97 52.37 24.6 48.27C23.78 45.84 24.45 43.19 26.02 41.22C26.66 40.41 27.45 39.72 28.17 38.98C29.37 37.75 30.58 36.52 31.78 35.29C34.32 32.67 38.39 28.16 41.18 26.19C48.12 21.28 56.55 20.56 64.4 23.64C67.42 24.82 70.2 26.6 72.64 28.74C82.51 37.39 85.4 51.79 79.52 63.55C78.33 65.95 76.89 68.21 75.19 70.27C73.34 72.5 70.76 74.86 68.67 76.92C65.5 80.04 62.32 83.17 59.13 86.27C56.29 89.04 53.49 91.84 50.64 94.6C49.1 96.09 47.63 97.85 45.72 98.88C42.38 100.68 38.07 100.3 35.35 97.55Z"

/// The Sid mark in one colour. [width] is its width; the height follows the 82.56 x 100 proportions.
struct SidMark: View {
    var width: CGFloat = 18
    var tint: Color = Ag.brand

    init(width: CGFloat = 18, tint: Color = Ag.brand) {
        self.width = width
        self.tint = tint
    }

    var body: some View {
        Canvas { ctx, sz in
            let k = sz.width / 82.56
            ctx.fill(SVGPath.parse(SID_MARK_PATH).applying(CGAffineTransform(scaleX: k, y: k)), with: .color(tint))
        }
        .frame(width: width, height: width * (100 / 82.56))
        .accessibilityHidden(true)
    }
}
