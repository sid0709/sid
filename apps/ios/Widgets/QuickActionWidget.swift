import AppIntents
import SwiftUI
import WidgetKit

/// One thing of the person's choice (Edit Widget): search, a new tab, a new private tab, the code scanner or voice search.
/// For the Home Screen (small) and the Lock Screen (round, or a line over the clock).
struct QuickActionWidget: Widget {
    var body: some WidgetConfiguration {
        AppIntentConfiguration(kind: "org.sid.widget.action", intent: SidActionChoice.self, provider: QuickActionProvider()) {
            QuickActionView(action: $0.action)
        }
        .configurationDisplayName(Text(LocalizedStringResource("ios_widget_action_name", defaultValue: "Quick action")))
        .description(Text(LocalizedStringResource(
            "ios_widget_action_desc", defaultValue: "Opens Sid to do the one thing you choose.")))
        .supportedFamilies([.systemSmall, .accessoryCircular, .accessoryInline])
    }
}

struct QuickActionEntry: TimelineEntry {
    let date: Date
    let action: SidWidgetAction
}

struct QuickActionProvider: AppIntentTimelineProvider {
    func placeholder(in context: Context) -> QuickActionEntry {
        QuickActionEntry(date: .now, action: .newTab)
    }

    func snapshot(for configuration: SidActionChoice, in context: Context) async -> QuickActionEntry {
        QuickActionEntry(date: .now, action: configuration.action)
    }

    func timeline(for configuration: SidActionChoice, in context: Context) async -> Timeline<QuickActionEntry> {
        Timeline(entries: [QuickActionEntry(date: .now, action: configuration.action)], policy: .never)
    }
}

struct QuickActionView: View {
    @Environment(\.widgetFamily) private var family
    let action: SidWidgetAction

    var body: some View {
        switch family {
        case .accessoryCircular:
            Image(systemName: action.symbol)
                .font(.system(size: 22, weight: .semibold))
                .widgetAccentable()
                .accessibilityLabel(Text(action.longTitle))
                .widgetURL(action.link)
                .containerBackground(for: .widget) { AccessoryWidgetBackground() }
        case .accessoryInline:
            Label {
                Text(action.longTitle)
            } icon: {
                Image(systemName: action.symbol)
            }
            .widgetURL(action.link)
            .containerBackground(for: .widget) { Color.clear }
        default:
            QuickActionSmall(action: action)
                .widgetURL(action.link)
                .containerBackground(for: .widget) {
                    action == .privateTab ? WidgetPalette.privateWash : WidgetPalette.ground
                }
        }
    }
}

/// The Home Screen's square: the symbol large in the middle, the Sid mark and the action's name under it.
private struct QuickActionSmall: View {
    let action: SidWidgetAction

    var body: some View {
        let isPrivate = action == .privateTab
        let ink = isPrivate ? WidgetPalette.privateInk : WidgetPalette.accent
        VStack(alignment: .leading, spacing: 0) {
            WidgetMark(width: 22)
                .foregroundStyle(isPrivate ? WidgetPalette.privateInk : WidgetPalette.brand)
                .widgetAccentable()
            Spacer(minLength: 6)
            Image(systemName: action.symbol)
                .font(.system(size: 34, weight: .semibold))
                .foregroundStyle(ink)
                .widgetAccentable()
            Spacer(minLength: 6)
            Text(action.longTitle)
                .font(.system(size: 15, weight: .semibold))
                .foregroundStyle(isPrivate ? Color.white : WidgetPalette.ink)
                .lineLimit(2)
                .minimumScaleFactor(0.8)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Text(action.longTitle))
    }
}
