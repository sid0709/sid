import SwiftUI
import WidgetKit

/// Search from the Home Screen or the Lock Screen. Small: the Sid mark and a search pill (one tap target, as a small widget
/// has). Medium: the search pill and four buttons, new tab, private tab, scan a code and voice search. Lock Screen: a search
/// pill, a round search button, or a line over the clock.
struct SearchWidget: Widget {
    var body: some WidgetConfiguration {
        StaticConfiguration(kind: "org.sid.widget.search", provider: StillProvider()) { _ in
            SearchWidgetView()
        }
        .configurationDisplayName(Text(LocalizedStringResource("ios_widget_search_name", defaultValue: "Search")))
        .description(Text(LocalizedStringResource(
            "ios_widget_search_desc",
            defaultValue: "Search the web, or open a new tab, a private tab, the code scanner or voice search.")))
        .supportedFamilies([.systemSmall, .systemMedium, .accessoryCircular, .accessoryRectangular, .accessoryInline])
    }
}

struct SearchWidgetView: View {
    @Environment(\.widgetFamily) private var family

    var body: some View {
        switch family {
        case .systemMedium:
            SearchMedium()
                .containerBackground(for: .widget) { WidgetPalette.ground }
        case .accessoryCircular:
            Image(systemName: "magnifyingglass")
                .font(.system(size: 22, weight: .semibold))
                .widgetAccentable()
                .accessibilityLabel(Text(SidWidgetAction.search.longTitle))
                .widgetURL(SidWidgetAction.search.link)
                .containerBackground(for: .widget) { AccessoryWidgetBackground() }
        case .accessoryRectangular:
            SearchLockPill()
                .widgetURL(SidWidgetAction.search.link)
                .containerBackground(for: .widget) { Color.clear }
        case .accessoryInline:
            Label {
                Text(SidWidgetAction.search.longTitle)
            } icon: {
                Image(systemName: "magnifyingglass")
            }
            .widgetURL(SidWidgetAction.search.link)
            .containerBackground(for: .widget) { Color.clear }
        default:
            SearchSmall()
                .widgetURL(SidWidgetAction.search.link)
                .containerBackground(for: .widget) { WidgetPalette.ground }
        }
    }
}

/// The search pill of the Home Screen widgets: the Sid mark, the address field's words and a magnifying glass.
private struct SearchPill: View {
    var compact = false

    var body: some View {
        HStack(spacing: 8) {
            Image(systemName: "magnifyingglass")
                .font(.system(size: compact ? 14 : 15, weight: .semibold))
                .foregroundStyle(WidgetPalette.accent)
                .widgetAccentable()
            Text(compact
                ? SidWidgetAction.search.shortTitle
                : LocalizedStringResource("ios_widget_search_field", defaultValue: "Search or type a web address"))
                .font(.system(size: compact ? 15 : 15, weight: compact ? .semibold : .regular))
                .foregroundStyle(WidgetPalette.muted)
                .lineLimit(1)
                .minimumScaleFactor(0.8)
            Spacer(minLength: 0)
        }
        .padding(.horizontal, 14)
        .frame(maxWidth: .infinity, minHeight: 44)
        .background(WidgetPalette.card, in: Capsule())
    }
}

private struct SearchSmall: View {
    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            WidgetMark(width: 26)
                .foregroundStyle(WidgetPalette.brand)
                .widgetAccentable()
            Spacer(minLength: 8)
            Text(verbatim: "Sid")
                .font(.system(size: 20, weight: .bold))
                .foregroundStyle(WidgetPalette.ink)
                .padding(.bottom, 8)
            SearchPill(compact: true)
        }
    }
}

private struct SearchMedium: View {
    private let buttons: [SidWidgetAction] = [.newTab, .privateTab, .scan, .voice]

    var body: some View {
        VStack(spacing: 10) {
            Link(destination: SidWidgetAction.search.link) {
                HStack(spacing: 10) {
                    WidgetMark(width: 20)
                        .foregroundStyle(WidgetPalette.brand)
                        .widgetAccentable()
                    SearchPill()
                }
            }
            HStack(spacing: 8) {
                ForEach(buttons, id: \.self) { action in
                    Link(destination: action.link) { ActionTile(action: action) }
                }
            }
        }
        .frame(maxHeight: .infinity)
    }
}

/// One of the medium widget's buttons: a rounded square with the symbol, its name under it. The private tab's is drawn in
/// the purple night of private tabs.
private struct ActionTile: View {
    let action: SidWidgetAction

    var body: some View {
        let isPrivate = action == .privateTab
        VStack(spacing: 4) {
            Image(systemName: action.symbol)
                .font(.system(size: 18, weight: .semibold))
                .foregroundStyle(isPrivate ? WidgetPalette.privateInk : WidgetPalette.accent)
                .widgetAccentable()
                .frame(maxWidth: .infinity, minHeight: 40)
                .background(
                    isPrivate ? WidgetPalette.privateWash : WidgetPalette.card,
                    in: RoundedRectangle(cornerRadius: 12, style: .continuous))
            Text(action.shortTitle)
                .font(.system(size: 11, weight: .medium))
                .foregroundStyle(WidgetPalette.muted)
                .lineLimit(1)
                .minimumScaleFactor(0.7)
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Text(action.longTitle))
        .accessibilityAddTraits(.isButton)
    }
}

/// The Lock Screen's search pill: drawn on the system's own ground for these widgets, in the Lock Screen's tint.
private struct SearchLockPill: View {
    var body: some View {
        ZStack {
            AccessoryWidgetBackground()
                .clipShape(Capsule())
            HStack(spacing: 6) {
                Image(systemName: "magnifyingglass")
                    .font(.system(size: 15, weight: .semibold))
                Text(SidWidgetAction.search.shortTitle)
                    .font(.system(size: 15, weight: .semibold))
                    .lineLimit(1)
                Spacer(minLength: 4)
                WidgetMark(width: 14)
                    .widgetAccentable()
            }
            .padding(.horizontal, 12)
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Text(SidWidgetAction.search.longTitle))
    }
}
