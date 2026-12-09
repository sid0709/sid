import SwiftUI

/// A row of a library list (the design's `.li`): a `lead` tile, the `lines` (a title and a line or two under it) and
/// what the row ends with. It is 62 pt high at least and turns to the wash colour while a finger is on it. A row that
/// ends with a button takes less room at its end (`endPadding`) so the button's icon lines up with a plain row's text.
struct LibraryRow<Lead: View, Trailing: View, Lines: View>: View {
    @Environment(\.sid) private var sid
    let onClick: (() -> Void)?
    let endPadding: CGFloat
    let lead: Lead
    let trailing: Trailing
    let lines: Lines
    @State private var held = false

    init(
        onClick: (() -> Void)?, endPadding: CGFloat = 18, @ViewBuilder lead: () -> Lead,
        @ViewBuilder trailing: () -> Trailing, @ViewBuilder lines: () -> Lines
    ) {
        self.onClick = onClick
        self.endPadding = endPadding
        self.lead = lead()
        self.trailing = trailing()
        self.lines = lines()
    }

    private var hasTrailing: Bool { !(Trailing.self is EmptyView.Type) }

    var body: some View {
        HStack(spacing: 0) {
            main
            if hasTrailing {
                HStack(spacing: 13) { trailing }
                    .padding(.vertical, 8)
                    .padding(.trailing, endPadding)
            }
        }
        .frame(maxWidth: .infinity, minHeight: 62)
        .background(held ? sid.wash : sid.bg)
    }

    /// The part that opens the row. It reaches to the row's edges, so the whole row can be pressed, but not under the
    /// buttons at its end: those are separate buttons.
    @ViewBuilder
    private var main: some View {
        let content = HStack(spacing: 13) {
            lead
            VStack(alignment: .leading, spacing: 0) { lines }
                .frame(maxWidth: .infinity, alignment: .leading)
        }
        .padding(.leading, 18)
        .padding(.vertical, 8)
        .padding(.trailing, hasTrailing ? 13 : endPadding)
        .frame(maxWidth: .infinity, minHeight: 62, alignment: .leading)
        if let onClick {
            Button(action: onClick) { content.contentShape(Rectangle()) }
                .buttonStyle(LibraryRowHold(held: $held))
        } else {
            content
        }
    }
}

extension LibraryRow where Trailing == EmptyView {
    init(onClick: (() -> Void)?, endPadding: CGFloat = 18, @ViewBuilder lead: () -> Lead, @ViewBuilder lines: () -> Lines) {
        self.init(onClick: onClick, endPadding: endPadding, lead: lead, trailing: { EmptyView() }, lines: lines)
    }
}

/// Tells a row whether a finger is on it, so the whole row can turn to the wash colour (the design's `.li:active`).
private struct LibraryRowHold: ButtonStyle {
    @Binding var held: Bool

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .onChange(of: configuration.isPressed) { _, pressed in held = pressed }
    }
}

/// The title of a row: `lines` lines at the most.
struct LibraryRowTitle: View {
    let text: String
    var lines = 1

    init(_ text: String, lines: Int = 1) {
        self.text = text
        self.lines = lines
    }

    var body: some View {
        LibText(text, size: 15.5, weight: 600, maxLines: lines)
    }
}

/// A line under a row's title.
struct LibraryRowSub: View {
    @Environment(\.sid) private var sid
    let text: String

    init(_ text: String) {
        self.text = text
    }

    var body: some View {
        LibText(text, size: 12.5, color: sid.muted)
    }
}

/// The small word at the end of a row, such as the time of a visit.
struct LibraryRowMeta: View {
    @Environment(\.sid) private var sid
    let text: String

    init(_ text: String) {
        self.text = text
    }

    var body: some View {
        LibText(text, size: 12, color: sid.muted)
    }
}

/// The square in front of a row that is not a site: the design's `.fav` on the wash colour, with an `icon` in the accent.
struct LibraryRowTile: View {
    @Environment(\.sid) private var sid
    let icon: String

    var body: some View {
        SidIcon(icon, tint: sid.accent)
            .frame(width: 34, height: 34)
            .background(sid.wash, in: RoundedRectangle(cornerRadius: 10))
    }
}

/// A round 44 pt button at the end of a row (the design's `.sg-fill`): `icon` in the muted colour, named `label` for
/// screen readers.
struct LibraryRowButton: View {
    @Environment(\.sid) private var sid
    let icon: String
    let label: String
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            SidIcon(icon, size: 20, tint: sid.muted)
                .frame(width: 44, height: 44)
        }
        .buttonStyle(LibraryPressStyle(rest: .clear, held: sid.pill, shape: Circle()))
        .accessibilityLabel(label)
    }
}

/// A three-dot button that opens a popover with `items`; they are given a function that closes it.
struct LibraryRowMenu<Items: View>: View {
    @EnvironmentObject private var overlays: LibraryOverlays
    @State private var anchor = LibraryAnchorBox()
    let label: String
    let items: (_ close: @escaping () -> Void) -> Items

    init(label: String, @ViewBuilder items: @escaping (_ close: @escaping () -> Void) -> Items) {
        self.label = label
        self.items = items
    }

    var body: some View {
        LibraryRowButton(icon: "dots", label: label) {
            let overlays = self.overlays
            overlays.showPopover(anchor: anchor.frame) { items { overlays.closePopover() } }
        }
        .libraryAnchor(anchor)
    }
}

/// A day's heading in a list (the design's `.li-h`).
struct LibraryDayHeading: View {
    @Environment(\.sid) private var sid
    let label: String

    var body: some View {
        LibText(label, size: 13, color: sid.muted, weight: 700)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(EdgeInsets(top: 16, leading: 20, bottom: 6, trailing: 20))
            .accessibilityAddTraits(.isHeader)
    }
}

/// What a list says when it has nothing to show (the design's `.empty`): an `icon`, a bold `title` and a `message`.
struct LibraryEmpty: View {
    @Environment(\.sid) private var sid
    let icon: String
    let title: String
    var message: String?

    var body: some View {
        VStack(spacing: 0) {
            SidIcon(icon, size: 42, tint: sid.accent)
            LibText(title, size: 16.5, weight: 700, height: 1.6, maxLines: nil, align: .center)
                .padding(.top, 8)
            if let message {
                LibText(message, size: 14, color: sid.muted, height: 1.6, maxLines: nil, align: .center)
                    .padding(.top, 2)
            }
        }
        .frame(maxWidth: .infinity)
        .padding(.horizontal, 30)
        .padding(.vertical, 56)
        .accessibilityElement(children: .combine)
    }
}

/// The list of a page (the design's `.lib-body`): it scrolls, hides its scroll bar, and keeps 28 pt and the gesture
/// bar's room under its last row.
struct LibraryList<Rows: View>: View {
    let rows: Rows

    init(@ViewBuilder rows: () -> Rows) {
        self.rows = rows()
    }

    var body: some View {
        ScrollView {
            LazyVStack(spacing: 0) { rows }
                .padding(.bottom, 28 + safeBottom())
        }
        .scrollIndicators(.hidden)
        .scrollDismissesKeyboard(.immediately)
    }
}

/// What the end of a list shows while the next page comes: the reload icon, turning.
struct LibraryLoadingMore: View {
    @Environment(\.sid) private var sid

    var body: some View {
        TimelineView(.animation) { timeline in
            let turn = timeline.date.timeIntervalSinceReferenceDate.truncatingRemainder(dividingBy: 0.8) / 0.8 * 360
            SidIcon("reload", tint: sid.accent)
                .rotationEffect(.degrees(turn))
        }
        .frame(maxWidth: .infinity)
        .padding(16)
    }
}
