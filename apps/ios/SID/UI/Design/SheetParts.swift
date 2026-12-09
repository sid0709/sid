import SwiftUI

// The parts a sheet is built from, as the prototype's overlays.css draws them: the head (`.sh-h`), the small pill beside it
// (`.chip-btn`), a group of rows (`.lst`, `.row`), a hint (`.hint`). The names and the numbers are those of the Android
// app's SheetParts.kt, so the two sheets come out alike.

/// Text as the design sets it: `size` in points (the CSS px), `weight` as the CSS number, `lineHeight` as the CSS multiple
/// and `spacing` as the CSS `letter-spacing` in em. The line is centred in its box the way a browser does it. A `color`
/// of nil is the ink colour. `maxLines` of nil lets the text wrap; any other number ends the last line in an ellipsis.
struct SheetText: View {
    @Environment(\.sid) private var sid
    private let content: Text
    private let size: CGFloat
    private let color: Color?
    private let weight: Int
    private let lineHeight: CGFloat
    private let spacing: CGFloat
    private let align: TextAlignment
    private let maxLines: Int?
    private let tabular: Bool
    private let mono: Bool

    init(
        _ text: String, size: CGFloat, color: Color? = nil, weight: Int = 400, lineHeight: CGFloat = 1.45, spacing: CGFloat = 0,
        align: TextAlignment = .leading, maxLines: Int? = nil, tabular: Bool = false, mono: Bool = false
    ) {
        self.init(Text(verbatim: text), size: size, color: color, weight: weight, lineHeight: lineHeight, spacing: spacing,
                  align: align, maxLines: maxLines, tabular: tabular, mono: mono)
    }

    /// Text made of parts in other weights or faces (the match in a suggestion, the sample in a note).
    init(
        _ text: Text, size: CGFloat, color: Color? = nil, weight: Int = 400, lineHeight: CGFloat = 1.45, spacing: CGFloat = 0,
        align: TextAlignment = .leading, maxLines: Int? = nil, tabular: Bool = false, mono: Bool = false
    ) {
        content = text
        self.size = size
        self.color = color
        self.weight = weight
        self.lineHeight = lineHeight
        self.spacing = spacing
        self.align = align
        self.maxLines = maxLines
        self.tabular = tabular
        self.mono = mono
    }

    var body: some View {
        AgLines(size: size, lh: lineHeight, maxLines: maxLines, align: align) {
            content
                .font(mono ? .system(size: size, design: .monospaced) : agFont(size, weight, tnum: tabular))
                .foregroundStyle(color ?? sid.ink)
                .tracking(spacing * size)
        }
    }
}

/// What a pressed row, chip or round button does in the design (`:active { background: var(--pill) }`): the shape takes
/// the pill colour. With a `base`, the colour the shape has at rest, the pill colour goes over it.
struct SheetTapStyle<S: Shape>: ButtonStyle {
    @Environment(\.sid) private var sid
    let shape: S
    var base: Color?

    init(shape: S, base: Color? = nil) {
        self.shape = shape
        self.base = base
    }

    func makeBody(configuration: Configuration) -> some View {
        let rest = base ?? .clear
        let pressed = base.map { composite(sid.pill, over: $0) } ?? sid.pill
        configuration.label
            .background(configuration.isPressed ? pressed : rest, in: shape)
            .contentShape(shape)
    }
}

/// The head of a sheet (`.sh-h`): a leading picture, a title and a line under it, and what comes trailing. Dragging it down
/// closes the sheet.
struct SheetHeader<Leading: View, Trailing: View>: View {
    @Environment(\.sid) private var sid
    let title: String
    let subtitle: String?
    let leading: Leading
    let trailing: Trailing

    init(title: String, subtitle: String?, @ViewBuilder leading: () -> Leading, @ViewBuilder trailing: () -> Trailing) {
        self.title = title
        self.subtitle = subtitle
        self.leading = leading()
        self.trailing = trailing()
    }

    var body: some View {
        HStack(spacing: 12) {
            leading
            VStack(alignment: .leading, spacing: 0) {
                SheetText(title, size: 16, weight: 700, maxLines: 1)
                    .accessibilityAddTraits(.isHeader)
                if let subtitle {
                    SheetText(subtitle, size: 13, color: sid.muted, maxLines: 1)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            trailing
        }
        .padding(EdgeInsets(top: 2, leading: 2, bottom: 14, trailing: 2))
        .contentShape(Rectangle())
        .sheetDraggable()
    }
}

extension SheetHeader where Trailing == EmptyView {
    init(title: String, subtitle: String?, @ViewBuilder leading: () -> Leading) {
        self.init(title: title, subtitle: subtitle, leading: leading) { EmptyView() }
    }
}

/// The small pill beside a header (`.chip-btn`): an icon and, when there is one, a word or a number, in the accent colour.
struct SheetChip: View {
    @Environment(\.sid) private var sid
    let icon: String
    let text: String?
    let description: String
    let action: () -> Void

    init(icon: String, text: String? = nil, description: String, action: @escaping () -> Void) {
        self.icon = icon
        self.text = text
        self.description = description
        self.action = action
    }

    var body: some View {
        Button(action: action) {
            HStack(spacing: 6) {
                SidIcon(icon, size: 16, tint: sid.accent)
                if let text { SheetText(text, size: 13, color: sid.accent, weight: 650, maxLines: 1) }
            }
            .padding(.horizontal, 12)
            .frame(height: 34)
        }
        .buttonStyle(SheetTapStyle(shape: Capsule(), base: sid.wash))
        .accessibilityLabel(description)
    }
}

/// A group of rows on a wash panel with 18 pt corners (`.lst`); rows are 54 pt or taller and a hairline apart.
struct SheetList<Content: View>: View {
    @Environment(\.sid) private var sid
    private let content: Content

    init(@ViewBuilder content: () -> Content) { self.content = content() }

    var body: some View {
        VStack(spacing: 0) { content }
            .frame(maxWidth: .infinity)
            .background(sid.wash)
            // Every row draws a line over itself; the first one has none, so the panel's own colour covers it.
            .overlay(alignment: .top) { sid.wash.frame(height: 1).allowsHitTesting(false) }
            .clipShape(RoundedRectangle(cornerRadius: 18))
    }
}

/// A row of a `SheetList` (`.row`): an icon, a label with a smaller line under it, and what comes trailing. Without an
/// `action` it is a plain row (for a stepper or a switch that handle the touch themselves). A `selected` other than nil
/// is what VoiceOver says of a choice among rows.
struct SheetRow<Trailing: View>: View {
    @Environment(\.sid) private var sid
    let label: String
    let icon: String?
    let small: String?
    let enabled: Bool
    let minHeight: CGFloat
    let selected: Bool?
    let action: (() -> Void)?
    let trailing: Trailing

    init(
        _ label: String, icon: String? = nil, small: String? = nil, enabled: Bool = true, minHeight: CGFloat = 54,
        selected: Bool? = nil, action: (() -> Void)? = nil, @ViewBuilder trailing: () -> Trailing
    ) {
        self.label = label
        self.icon = icon
        self.small = small
        self.enabled = enabled
        self.minHeight = minHeight
        self.selected = selected
        self.action = action
        self.trailing = trailing()
    }

    var body: some View {
        Group {
            if let action {
                Button(action: action) { face }
                    .buttonStyle(SheetTapStyle(shape: Rectangle()))
                    .disabled(!enabled)
            } else {
                face
            }
        }
        // `.row+.row::before`: a 1 pt line from 52 in (16 padding, 22 icon, 14 gap) to the edge.
        .overlay(alignment: .top) { sid.line.frame(height: 1).padding(.leading, 52).allowsHitTesting(false) }
        .opacity(enabled ? 1 : 0.4)
        .accessibilityAddTraits(selected == true ? .isSelected : [])
    }

    private var face: some View {
        HStack(spacing: 14) {
            if let icon { SidIcon(icon, size: 22, tint: sid.muted) }
            VStack(alignment: .leading, spacing: 0) {
                SheetText(label, size: 15.5)
                if let small { SheetText(small, size: 12.5, color: sid.muted) }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            trailing
        }
        .padding(.horizontal, 16)
        .frame(minHeight: minHeight)
        .frame(maxWidth: .infinity)
        .contentShape(Rectangle())
    }
}

extension SheetRow where Trailing == EmptyView {
    init(
        _ label: String, icon: String? = nil, small: String? = nil, enabled: Bool = true, minHeight: CGFloat = 54,
        selected: Bool? = nil, action: (() -> Void)? = nil
    ) {
        self.init(label, icon: icon, small: small, enabled: enabled, minHeight: minHeight, selected: selected, action: action) {
            EmptyView()
        }
    }
}

/// The arrow at the end of a row that opens another screen (`.chev`).
struct SheetChevron: View {
    @Environment(\.sid) private var sid

    var body: some View {
        SidIcon("chev", size: 18, tint: sid.muted).opacity(0.7)
    }
}

/// A short paragraph under a group (`.hint`).
struct SheetHint: View {
    @Environment(\.sid) private var sid
    let text: String

    init(_ text: String) { self.text = text }

    var body: some View {
        SheetText(text, size: 12.5, color: sid.muted, lineHeight: 1.5)
            .padding(EdgeInsets(top: 8, leading: 4, bottom: 0, trailing: 4))
    }
}

/// A small heading over a group (`.grp h3`).
struct SheetCaption: View {
    @Environment(\.sid) private var sid
    let text: String

    init(_ text: String) { self.text = text }

    var body: some View {
        SheetText(text, size: 12.5, color: sid.muted, weight: 700, spacing: 0.03)
            .padding(EdgeInsets(top: 0, leading: 8, bottom: 8, trailing: 8))
            .accessibilityAddTraits(.isHeader)
    }
}

/// The icon tile of a header (`.fav.sid`): the wash colour with a picture in it, as big as a site's tile.
struct SheetIconTile: View {
    @Environment(\.sid) private var sid
    let icon: String
    var tint: Color?

    init(_ icon: String, tint: Color? = nil) {
        self.icon = icon
        self.tint = tint
    }

    var body: some View {
        SidIcon(icon, tint: tint ?? sid.brand)
            .frame(width: 34, height: 34)
            .background(sid.wash, in: RoundedRectangle(cornerRadius: 10))
    }
}
