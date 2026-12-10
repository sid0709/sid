import SwiftUI

// What every Settings page is made of, drawn as the design's `.grp`, `.lst`, `.row` and `.hint` (overlays.css). One
// row is one touch target and one VoiceOver element: the switch inside a switch row and the check inside a choice row
// are only drawn, the whole row toggles or selects. Rows belong in a SettingsCard, which cuts off the first divider.

/// The design's `.row` height, and the 60 pt of a row with a second line or a switch (`swRow`).
private let plainRow: CGFloat = 54
private let tallRow: CGFloat = 60

/// The frame every row shares: the least height, a hairline above it (`.row+.row::before`, from 52 pt in; the first
/// one falls outside its card and is cut off), the pill colour while it is pressed, the wash colour while it is the
/// open page, and 40 % opacity while it is disabled (`.row[aria-disabled]`).
private struct RowFrame<Content: View>: View {
    @Environment(\.sid) private var sid
    let minHeight: CGFloat
    var pressed = false
    var highlighted = false
    var dimmed = false
    @ViewBuilder let content: Content

    var body: some View {
        content
            .frame(maxWidth: .infinity, minHeight: minHeight, alignment: .leading)
            .background(pressed ? sid.pill : (highlighted ? sid.wash : Color.clear))
            .overlay(alignment: .top) {
                Rectangle().fill(sid.line).frame(height: 1).padding(.leading, 52).offset(y: -1)
            }
            .opacity(dimmed ? 0.4 : 1)
            .animation(.easeOut(duration: 0.15), value: dimmed)
    }
}

/// Tells its owner whether a finger is on the button, and draws nothing itself: the row draws the press.
private struct PressReporter: ButtonStyle {
    @Binding var pressed: Bool

    func makeBody(configuration: Configuration) -> some View {
        configuration.label.onChange(of: configuration.isPressed) { _, now in pressed = now }
    }
}

/// A row that is one button, 16 pt from the sides and 14 pt between its parts. An `accessory` (a chip) is a button of its
/// own beside the row's: it stays outside the row's touch area and has its own VoiceOver element, while the pressed
/// colour still covers the whole row.
private struct RowButton<Label: View, Accessory: View>: View {
    @State private var pressed = false
    let minHeight: CGFloat
    let highlighted: Bool
    let enabled: Bool
    let traits: AccessibilityTraits
    let value: String
    let action: () -> Void
    let label: Label
    let accessory: Accessory

    private var hasAccessory: Bool { Accessory.self != EmptyView.self }

    init(
        minHeight: CGFloat,
        highlighted: Bool = false,
        enabled: Bool = true,
        traits: AccessibilityTraits = [],
        value: String = "",
        action: @escaping () -> Void,
        @ViewBuilder label: () -> Label,
        @ViewBuilder accessory: () -> Accessory
    ) {
        self.minHeight = minHeight
        self.highlighted = highlighted
        self.enabled = enabled
        self.traits = traits
        self.value = value
        self.action = action
        self.label = label()
        self.accessory = accessory()
    }

    var body: some View {
        RowFrame(minHeight: minHeight, pressed: pressed, highlighted: highlighted, dimmed: !enabled) {
            HStack(spacing: 0) {
                Button(action: action) {
                    label
                        .padding(.leading, 16)
                        .padding(.trailing, hasAccessory ? 14 : 16)
                        .padding(.vertical, 8)
                        .frame(maxWidth: .infinity, minHeight: minHeight, alignment: .leading)
                        .contentShape(Rectangle())
                }
                .buttonStyle(PressReporter(pressed: $pressed))
                .disabled(!enabled)
                .accessibilityAddTraits(traits)
                .accessibilityValue(value)
                if hasAccessory { accessory.padding(.trailing, 16) }
            }
        }
    }
}

extension RowButton where Accessory == EmptyView {
    init(
        minHeight: CGFloat,
        highlighted: Bool = false,
        enabled: Bool = true,
        traits: AccessibilityTraits = [],
        value: String = "",
        action: @escaping () -> Void,
        @ViewBuilder label: () -> Label
    ) {
        self.init(
            minHeight: minHeight, highlighted: highlighted, enabled: enabled, traits: traits, value: value,
            action: action, label: label, accessory: { EmptyView() }
        )
    }
}

/// The words of a row: the title (15.5 pt) and under it, when there is one, the muted second line (12.5 pt).
struct SettingsSummaryRow: View {
    @Environment(\.sid) private var sid
    let title: String
    var summary: String?
    var titleColor: Color?

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            SettingsText(title, size: 15.5, color: titleColor ?? sid.ink)
            if let summary, !summary.isEmpty { SettingsText(summary, size: 12.5, color: sid.muted) }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// A row that does nothing when pressed, for what is not a button: a sample, a field, a stepper.
struct SettingsStaticRow<Content: View>: View {
    var minHeight: CGFloat = plainRow
    var dimmed = false
    @ViewBuilder let content: Content

    var body: some View {
        RowFrame(minHeight: minHeight, dimmed: dimmed) {
            HStack(spacing: 14) { content }
                .padding(.horizontal, 16)
                .padding(.vertical, 8)
        }
    }
}

/// A row with a title, a second line if `summary` is given, an `icon` in front and anything at its end. It acts when
/// `onClick` is given (what `trailing` holds is then a button of its own beside the row's); `enabled` false dims it as
/// the design dims a disabled row.
struct SettingsRow<Trailing: View>: View {
    @Environment(\.sid) private var sid
    let title: String
    var summary: String?
    var icon: String?
    var iconTint: Color?
    var enabled = true
    var onClick: (() -> Void)?
    @ViewBuilder let trailing: Trailing

    var body: some View {
        let height = summary == nil ? plainRow : tallRow
        if let onClick {
            RowButton(minHeight: height, enabled: enabled, action: onClick, label: { words }, accessory: { trailing })
        } else {
            RowFrame(minHeight: height, dimmed: !enabled) {
                HStack(spacing: 14) {
                    words
                    trailing
                }
                .padding(.horizontal, 16)
                .padding(.vertical, 8)
            }
        }
    }

    private var words: some View {
        HStack(spacing: 14) {
            if let icon { SidIcon(icon, size: 22, tint: iconTint ?? sid.muted) }
            SettingsSummaryRow(title: title, summary: summary)
        }
    }
}

extension SettingsRow where Trailing == EmptyView {
    init(
        title: String,
        summary: String? = nil,
        icon: String? = nil,
        iconTint: Color? = nil,
        enabled: Bool = true,
        onClick: (() -> Void)? = nil
    ) {
        self.init(
            title: title, summary: summary, icon: icon, iconTint: iconTint, enabled: enabled, onClick: onClick,
            trailing: { EmptyView() }
        )
    }
}

/// A row with the system switch at its end. The switch is what is pressed, as in the iOS Settings app, and VoiceOver
/// reads the row's words as the switch's label.
struct SettingsSwitchRow: View {
    @Environment(\.sid) private var sid
    let title: String
    var summary: String?
    let checked: Bool
    var enabled = true
    let onChange: (Bool) -> Void

    var body: some View {
        RowFrame(minHeight: tallRow) {
            Toggle(isOn: Binding(get: { checked }, set: { onChange($0) })) {
                SettingsSummaryRow(title: title, summary: summary)
                    .padding(.trailing, 6)
            }
            .toggleStyle(.switch)
            .tint(sid.accent)
            .disabled(!enabled)
            .padding(.horizontal, 16)
            .padding(.vertical, 8)
        }
        .opacity(enabled ? 1 : 0.4)
    }
}

/// A row that is one choice of a list: the chosen one carries the accent check.
struct SettingsRadioRow: View {
    @Environment(\.sid) private var sid
    let title: String
    var summary: String?
    let selected: Bool
    let onSelect: () -> Void

    var body: some View {
        RowButton(
            minHeight: summary == nil ? plainRow : tallRow, traits: selected ? .isSelected : [], action: onSelect
        ) {
            HStack(spacing: 14) {
                SettingsSummaryRow(title: title, summary: summary)
                if selected { SidIcon("check", size: 22, tint: sid.accent) }
            }
        }
    }
}

/// A row that goes somewhere. `inPane` is the two-pane layout: the row then marks the open section (a wash behind it,
/// its title in the accent colour) and has no chevron.
struct SettingsEntryRow: View {
    @Environment(\.sid) private var sid
    let title: String
    var summary: String?
    var selected = false
    var inPane = false
    let onClick: () -> Void

    var body: some View {
        RowButton(minHeight: tallRow, highlighted: selected, traits: selected ? .isSelected : [], action: onClick) {
            HStack(spacing: 14) {
                SettingsSummaryRow(title: title, summary: summary, titleColor: selected ? sid.accent : sid.ink)
                if !inPane { SidIcon("chev", size: 18, tint: sid.muted.opacity(0.7)) }
            }
        }
    }
}

/// `.grp h3`: the small muted heading above a group.
struct SettingsHeading: View {
    @Environment(\.sid) private var sid
    let text: String

    var body: some View {
        SettingsText(text, size: 12.5, weight: 700, color: sid.muted, spacing: 0.03)
            .padding(.horizontal, 8)
            .padding(.bottom, 8)
            .accessibilityAddTraits(.isHeader)
    }
}

/// `.hint`: explaining text under a group of rows.
struct SettingsNote: View {
    @Environment(\.sid) private var sid
    let text: String
    var color: Color?

    init(_ text: String, color: Color? = nil) {
        self.text = text
        self.color = color
    }

    var body: some View {
        SettingsText(text, size: 12.5, color: color ?? sid.muted, lineHeight: 1.5)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, 4)
            .padding(.top, 8)
    }
}

/// `.grp`: an optional heading and what belongs under it, 20 pt above the next group.
struct SettingsGroup<Content: View>: View {
    var title: String?
    @ViewBuilder let content: Content

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if let title { SettingsHeading(text: title) }
            content
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.bottom, 20)
    }
}

/// `.grp .lst`: rows on the card colour with rounded corners and a hairline round them (`box-shadow: 0 0 0 1px`). In a
/// sheet (`inSheet`) the list is the wash colour with no hairline, as the design draws it there.
struct SettingsCard<Content: View>: View {
    @Environment(\.sid) private var sid
    var inSheet = false
    @ViewBuilder let content: Content

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 18)
        VStack(spacing: 0) { content }
            .frame(maxWidth: .infinity)
            .background(inSheet ? sid.wash : sid.card)
            .clipShape(shape)
            .overlay {
                if !inSheet { shape.inset(by: -0.5).stroke(sid.line, lineWidth: 1) }
            }
    }
}
