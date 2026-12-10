import SwiftUI

// The icons of the browser, drawn as the design draws them: 24 x 24 lines, 1.8 thick, round ends. The names are those of
// the prototype's icon sheet (`i-back`, `i-bm`, `i-download`, ...). The ones the agent screens share are in `ICONS`
// (AgentIcons.swift); the rest are here.

private let BROWSER_ICONS: [String: IconSpec] = [
    "dots": IconSpec(paths: [circ(5.5, 12, 1.9), circ(12, 12, 1.9), circ(18.5, 12, 1.9)], fill: true),
    "shield-off": IconSpec(paths: ["M12 3.5l7 2.6v5.4c0 4.3-2.8 7.4-7 9-4.2-1.6-7-4.7-7-9V6.1z", "M5 5l14 14"]),
    "share": IconSpec(paths: ["M12 15V4M8 7.5L12 3.5l4 4", "M6.5 11H6a1.5 1.5 0 0 0-1.5 1.5v6A1.5 1.5 0 0 0 6 20h12a1.5 1.5 0 0 0 1.5-1.5v-6A1.5 1.5 0 0 0 18 11h-.5"]),
    "bm": IconSpec(paths: ["M7 4h10a1 1 0 0 1 1 1v15l-6-4.2L6 20V5a1 1 0 0 1 1-1z"]),
    "bm-on": IconSpec(paths: ["M7 4h10a1 1 0 0 1 1 1v15l-6-4.2L6 20V5a1 1 0 0 1 1-1z"], fill: true),
    "book": IconSpec(paths: ["M4 5.5h5.5A2.5 2.5 0 0 1 12 8v11.5a2 2 0 0 0-2-2H4zM20 5.5h-5.5A2.5 2.5 0 0 0 12 8v11.5a2 2 0 0 1 2-2h6z"]),
    "download": IconSpec(paths: ["M12 4v11M7.5 10.5L12 15l4.5-4.5M5 19h14"]),
    "find": IconSpec(paths: ["M7 3.5h6.5L18 8v3.5", "M7 3.5a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2h3.5", circ(15.5, 16.5, 3), "M17.8 18.8L20.5 21.5"]),
    "text": IconSpec(paths: ["M3.5 18l4.2-11 4.2 11M5 14h5.4", "M13.5 18l3.2-8 3.2 8M14.7 15.5h4"]),
    "folder": IconSpec(paths: ["M3.5 7.5a2 2 0 0 1 2-2h3.8l2 2.2h7.2a2 2 0 0 1 2 2V17a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z"]),
    "fill": IconSpec(paths: ["M17 17L7.5 7.5M7.5 15.5v-8h8"]),
    "home": IconSpec(paths: ["M4.5 11L12 4.5l7.5 6.5V19a1 1 0 0 1-1 1h-4v-5.5h-5V20h-4a1 1 0 0 1-1-1z"]),
    "lock-open": IconSpec(paths: [rr(5.5, 10.5, 13, 9.5, 2.5), "M8.5 10.5V8a3.5 3.5 0 0 1 6.8-1.2"]),
    "gate": IconSpec(paths: ["M12 3.8l8.2 8.2-8.2 8.2L3.8 12z", "M12 8.6v4.2M12 15.4v.2"]),
    "volume": IconSpec(paths: ["M4 9.5h3.5L12 6v12l-4.5-3.5H4z", "M15.5 9a4 4 0 0 1 0 6M18 6.5a7.5 7.5 0 0 1 0 11"]),
    "checklist": IconSpec(paths: ["M4.5 7l1.5 1.5L9 5.5M4.5 15.5L6 17l3-3M12 7h7.5M12 15.5h7.5"]),
]

/// A design icon. `size` is the box of the design's `.ic` (24 unless the CSS says otherwise); `tint` defaults to `sid.ink`.
struct SidIcon: View {
    @Environment(\.sid) private var sid
    let name: String
    var size: CGFloat = 24
    var tint: Color?
    var stroke: CGFloat = 1.8

    init(_ name: String, size: CGFloat = 24, tint: Color? = nil, stroke: CGFloat = 1.8) {
        self.name = name
        self.size = size
        self.tint = tint
        self.stroke = stroke
    }

    var body: some View {
        let spec = BROWSER_ICONS[name] ?? MORE_ICONS[name] ?? ICONS[name] ?? ICONS["x"]!
        let color = tint ?? sid.ink
        Canvas { ctx, sz in
            let k = sz.width / 24
            for (i, d) in spec.paths.enumerated() {
                let p = SVGPath.parse(d).applying(CGAffineTransform(scaleX: k, y: k))
                if spec.fill {
                    ctx.fill(p, with: .color(color))
                } else {
                    ctx.stroke(p, with: .color(color), style: StrokeStyle(lineWidth: (spec.widths[i] ?? stroke) * k, lineCap: .round, lineJoin: .round))
                }
            }
        }
        .frame(width: size, height: size)
        .accessibilityHidden(true)
    }
}
