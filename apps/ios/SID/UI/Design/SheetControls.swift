import SwiftUI

// The controls of the sheets, as the prototype's overlays.css draws them: the tile of the page menu (`.tile`), the switch
// (`.sw`), the text size stepper (`.step`), a figure with its name (`.stat`), the text box (`.lib-search`) and the turning
// ring. The names and the numbers are those of the Android app's SheetControls.kt.

/// A square-ish action of the page menu (`.tile`): a 54 pt rounded square with an icon and a short label under it. `on`
/// fills the square with the accent colour; it shrinks a little while pressed. A `toggle` tells VoiceOver whether it is on.
struct SheetTile: View {
    let icon: String
    let label: String
    let on: Bool
    let enabled: Bool
    let toggle: Bool
    let action: () -> Void

    init(icon: String, label: String, on: Bool, enabled: Bool, toggle: Bool, action: @escaping () -> Void) {
        self.icon = icon
        self.label = label
        self.on = on
        self.enabled = enabled
        self.toggle = toggle
        self.action = action
    }

    var body: some View {
        Button(action: action) { Text(label) }
            .buttonStyle(SheetTileStyle(icon: icon, label: label, on: on))
            .disabled(!enabled)
            .opacity(enabled ? 1 : 0.38)
            .accessibilityLabel(label)
            .accessibilityValue(toggle ? (on ? t("common_on") : t("common_off")) : "")
    }
}

/// How a tile is drawn; it needs to know whether it is pressed, which only a button style is told.
private struct SheetTileStyle: ButtonStyle {
    @Environment(\.sid) private var sid
    let icon: String
    let label: String
    let on: Bool

    func makeBody(configuration: Configuration) -> some View {
        VStack(spacing: 7) {
            SidIcon(icon, tint: on ? sid.onAccent : sid.ink)
                .frame(width: 54, height: 54)
                .background(on ? sid.accent : sid.wash, in: RoundedRectangle(cornerRadius: 18))
                .scaleEffect(configuration.isPressed ? 0.93 : 1)
                .animation(.agSpring(0.2), value: configuration.isPressed)
                .animation(.cssEase(0.2), value: on)
            SheetText(label, size: 12, weight: 620, lineHeight: 1.25, align: .center)
        }
        .padding(EdgeInsets(top: 8, leading: 2, bottom: 6, trailing: 2))
        .frame(maxWidth: .infinity)
        .contentShape(RoundedRectangle(cornerRadius: 16))
    }
}

/// The track and knob of a switch (`.sw`); the row around it takes the touch.
struct SheetSwitch: View {
    @Environment(\.sid) private var sid
    let checked: Bool

    init(checked: Bool) { self.checked = checked }

    var body: some View {
        Capsule()
            .fill(checked ? sid.accent : sid.muted.opacity(0.38))
            .frame(width: 51, height: 31)
            .animation(.cssEase(0.22), value: checked)
            .overlay(alignment: .leading) {
                Circle()
                    .fill(Color.white)
                    .frame(width: 27, height: 27)
                    .shadow(color: .black.opacity(0.3), radius: 2.5, x: 0, y: 2)
                    .offset(x: checked ? 22 : 2)
                    .animation(.agSpring(0.28), value: checked)
            }
            .accessibilityHidden(true)
    }
}

/// A row with a switch at its end; a tap anywhere on the row flips it.
struct SheetSwitchRow: View {
    let label: String
    let checked: Bool
    let small: String?
    let enabled: Bool
    let onToggle: () -> Void

    init(_ label: String, checked: Bool, small: String? = nil, enabled: Bool = true, onToggle: @escaping () -> Void) {
        self.label = label
        self.checked = checked
        self.small = small
        self.enabled = enabled
        self.onToggle = onToggle
    }

    var body: some View {
        SheetRow(label, small: small, enabled: enabled, minHeight: 62, action: onToggle) { SheetSwitch(checked: checked) }
            .accessibilityElement(children: .combine)
            .accessibilityValue(checked ? t("common_on") : t("common_off"))
    }
}

/// The "A−  100%  A+" control (`.step`): two 44 x 38 buttons around the value.
struct SheetStepper: View {
    let value: String
    let canLess: Bool
    let canMore: Bool
    let onLess: () -> Void
    let onMore: () -> Void

    init(value: String, canLess: Bool, canMore: Bool, onLess: @escaping () -> Void, onMore: @escaping () -> Void) {
        self.value = value
        self.canLess = canLess
        self.canMore = canMore
        self.onLess = onLess
        self.onMore = onMore
    }

    var body: some View {
        HStack(spacing: 6) {
            SheetStepButton(text: t("sheets_text_minus"), description: t("sheets_text_smaller"), enabled: canLess, action: onLess)
            SheetText(value, size: 15.5, weight: 700, align: .center, tabular: true)
                .frame(minWidth: 48)
            SheetStepButton(text: t("sheets_text_plus"), description: t("sheets_text_larger"), enabled: canMore, action: onMore)
        }
    }
}

private struct SheetStepButton: View {
    @Environment(\.sid) private var sid
    let text: String
    let description: String
    let enabled: Bool
    let action: () -> Void

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 12)
        Button(action: action) {
            SheetText(text, size: 15, weight: 750, align: .center)
                .accessibilityHidden(true)
                .frame(width: 44, height: 38)
        }
        .buttonStyle(SheetTapStyle(shape: shape, base: sid.card))
        .disabled(!enabled)
        .opacity(enabled ? 1 : 0.4)
        .accessibilityLabel(description)
    }
}

/// A number with its name under it (`.stat`), on a wash panel with 16 pt corners.
struct SheetStat: View {
    @Environment(\.sid) private var sid
    let value: String
    let label: String

    init(value: String, label: String) {
        self.value = value
        self.label = label
    }

    var body: some View {
        VStack(spacing: 0) {
            SheetText(value, size: 26, weight: 750, lineHeight: 1.15, spacing: -0.02, align: .center, tabular: true)
            SheetText(label, size: 12, color: sid.muted, align: .center)
        }
        .padding(.horizontal, 6)
        .padding(.vertical, 12)
        .frame(maxWidth: .infinity)
        .background(sid.wash, in: RoundedRectangle(cornerRadius: 16))
        .accessibilityElement(children: .combine)
    }
}

/// A one-line text box in the design's field shape (`.lib-search`): a 42 pt pill on the wash colour with an icon in front.
/// `label` is what it says while it is empty and what VoiceOver calls it. With `autofocus` it takes the keyboard as soon
/// as the sheet it is in has come up.
struct SheetField: View {
    @Environment(\.sid) private var sid
    @FocusState private var focused: Bool
    @Binding var text: String
    let label: String
    let icon: String
    var keyboard: UIKeyboardType
    var autofocus: Bool
    var onSubmit: (() -> Void)?

    init(
        text: Binding<String>, label: String, icon: String, keyboard: UIKeyboardType = .default, autofocus: Bool = false,
        onSubmit: (() -> Void)? = nil
    ) {
        _text = text
        self.label = label
        self.icon = icon
        self.keyboard = keyboard
        self.autofocus = autofocus
        self.onSubmit = onSubmit
    }

    var body: some View {
        HStack(spacing: 8) {
            SidIcon(icon, size: 18, tint: sid.muted)
            TextField("", text: $text, prompt: Text(label).foregroundColor(sid.muted))
                .font(agFont(16))
                .foregroundStyle(sid.ink)
                .tint(sid.ink)
                .focused($focused)
                .keyboardType(keyboard)
                .textInputAutocapitalization(keyboard == .URL ? .never : .sentences)
                .autocorrectionDisabled(keyboard == .URL)
                .submitLabel(.done)
                .onSubmit { onSubmit?() }
                .accessibilityLabel(label)
        }
        .padding(.horizontal, 14)
        .frame(height: 42)
        .background(sid.wash, in: Capsule())
        .task {
            guard autofocus else { return }
            try? await Task.sleep(nanoseconds: 150_000_000)
            focused = true
        }
    }
}

/// The turning ring (`spin` in the design): a three-quarter arc that goes round once in .8 s.
struct SheetSpinner: View {
    @Environment(\.sid) private var sid
    var size: CGFloat
    var tint: Color?

    init(size: CGFloat = 20, tint: Color? = nil) {
        self.size = size
        self.tint = tint
    }

    var body: some View {
        TimelineView(.animation) { timeline in
            let turn = timeline.date.timeIntervalSinceReferenceDate.truncatingRemainder(dividingBy: 0.8) / 0.8 * 360
            Circle()
                .trim(from: 0, to: 0.75)
                .stroke(tint ?? sid.accent, style: StrokeStyle(lineWidth: 2, lineCap: .round))
                .rotationEffect(.degrees(turn))
                .padding(1)
                .frame(width: size, height: size)
        }
        .accessibilityLabel(t("common_loading"))
    }
}
