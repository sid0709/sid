import SwiftUI

/// The design's text: `size` in pt and `weight` as the CSS gives them, `lineHeight` times the size (the page's 1.45
/// unless the CSS says otherwise), `spacing` in em; `tabular` gives digits of one width. Drawn by hand so no system
/// type style leaks in. A line sits in the middle of its line box, as in a browser (`AgLines`).
struct SettingsText: View {
    @Environment(\.sid) private var sid
    private let text: String
    private let size: CGFloat
    private let weight: Int
    private let color: Color?
    private let lineHeight: CGFloat
    private let spacing: CGFloat
    private let align: TextAlignment
    private let maxLines: Int?
    private let tabular: Bool
    private let monospace: Bool

    init(
        _ text: String,
        size: CGFloat = 14,
        weight: Int = 400,
        color: Color? = nil,
        lineHeight: CGFloat = 1.45,
        spacing: CGFloat = 0,
        align: TextAlignment = .leading,
        maxLines: Int? = nil,
        tabular: Bool = false,
        monospace: Bool = false
    ) {
        self.text = text
        self.size = size
        self.weight = weight
        self.color = color
        self.lineHeight = lineHeight
        self.spacing = spacing
        self.align = align
        self.maxLines = maxLines
        self.tabular = tabular
        self.monospace = monospace
    }

    var body: some View {
        AgLines(size: size, lh: lineHeight, maxLines: maxLines, align: align) {
            Text(text)
                .font(monospace ? .system(size: size, design: .monospaced) : agFont(size, weight, tnum: tabular))
                .foregroundStyle(color ?? sid.ink)
                .tracking(spacing * size)
        }
    }
}
