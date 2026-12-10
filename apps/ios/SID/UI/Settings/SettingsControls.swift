import SwiftUI

// The controls of the design's Settings that are not rows: the switch (`.sw`), the segmented control (`.seg`), the
// stepper (`.step`) and the address bar picker (`.bp`).

/// The design's switch (`.sw`): a 51 x 31 track, accent when on and the muted colour at 38 % when off, with a white thumb
/// that springs 20 pt across (`--spring`). It only shows the state; the row around it is what is pressed.
struct SettingsSwitch: View {
    @Environment(\.sid) private var sid
    let checked: Bool

    var body: some View {
        ZStack(alignment: .leading) {
            RoundedRectangle(cornerRadius: 16)
                .fill(checked ? sid.accent : sid.muted.opacity(0.38))
                .animation(.timingCurve(0.25, 0.1, 0.25, 1, duration: 0.22), value: checked)
            Circle()
                .fill(Color.white)
                .frame(width: 27, height: 27)
                .shadow(color: .black.opacity(0.3), radius: 2.5, x: 0, y: 2)
                .offset(x: checked ? 22 : 2)
                .animation(.agSpring(0.28), value: checked)
        }
        .frame(width: 51, height: 31)
        .accessibilityHidden(true)
    }
}

/// The design's segmented control (`.seg`): the choices side by side in a wash track, the chosen one lifted onto the card
/// colour. One choice is always on.
struct SettingsSegmented<Value: Hashable>: View {
    @Environment(\.sid) private var sid
    let options: [(value: Value, label: String)]
    let selected: Value
    let onSelect: (Value) -> Void

    var body: some View {
        HStack(spacing: 2) {
            ForEach(options.indices, id: \.self) { index in
                let option = options[index]
                segment(option.label, chosen: option.value == selected) { onSelect(option.value) }
            }
        }
        .padding(3)
        .background(sid.wash, in: RoundedRectangle(cornerRadius: 14))
    }

    private func segment(_ label: String, chosen: Bool, action: @escaping () -> Void) -> some View {
        let shape = RoundedRectangle(cornerRadius: 11)
        return Button(action: action) {
            SettingsText(label, size: 14, weight: 620, color: chosen ? sid.ink : sid.muted, maxLines: 1)
                .padding(.horizontal, 8)
                .frame(maxWidth: .infinity)
                .frame(height: 36)
                .background {
                    shape
                        .fill(chosen ? sid.card : sid.card.opacity(0))
                        .shadow(color: .black.opacity(chosen ? 0.16 : 0), radius: 1.5, x: 0, y: 1)
                }
                .contentShape(shape)
        }
        .buttonStyle(.plain)
        .animation(.timingCurve(0.25, 0.1, 0.25, 1, duration: 0.2), value: chosen)
        .accessibilityAddTraits(chosen ? .isSelected : [])
    }
}

/// The design's stepper (`.step`): a smaller button, the value, a larger button. A button whose action is nil is at its
/// end and is dimmed. Its buttons have the card colour, as in the design, so only their letters show on a card.
struct SettingsStepper: View {
    let value: String
    let smallerLabel: String
    let smallerDescription: String
    let onSmaller: (() -> Void)?
    let largerLabel: String
    let largerDescription: String
    let onLarger: (() -> Void)?

    var body: some View {
        HStack(spacing: 6) {
            StepButton(label: smallerLabel, description: smallerDescription, action: onSmaller)
            SettingsText(value, size: 15.5, weight: 700, align: .center, tabular: true)
                .frame(minWidth: 48)
            StepButton(label: largerLabel, description: largerDescription, action: onLarger)
        }
    }
}

private struct StepButton: View {
    @Environment(\.sid) private var sid
    let label: String
    let description: String
    let action: (() -> Void)?

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 12)
        Button { action?() } label: {
            SettingsText(label, size: 15, weight: 750, maxLines: 1)
                .frame(width: 44, height: 38)
                .contentShape(shape)
        }
        .buttonStyle(SettingsPress(shape: shape, fill: sid.card, pressed: sid.pill))
        .disabled(action == nil)
        .opacity(action == nil ? 0.38 : 1)
        .accessibilityLabel(description)
    }
}

/// The design's address bar picker (`.bp`): two cards, each with a little phone that has the address bar where that
/// choice puts it. The chosen card has an accent ring and accent colours.
struct SettingsBarPicker: View {
    let onTop: Bool
    let onChange: (Bool) -> Void
    let bottomLabel: String
    let topLabel: String

    var body: some View {
        HStack(spacing: 10) {
            BarChoice(label: bottomLabel, atTop: false, selected: !onTop) { onChange(false) }
            BarChoice(label: topLabel, atTop: true, selected: onTop) { onChange(true) }
        }
    }
}

private struct BarChoice: View {
    @Environment(\.sid) private var sid
    let label: String
    let atTop: Bool
    let selected: Bool
    let action: () -> Void

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 18)
        let ink = selected ? sid.accent : sid.ink
        Button(action: action) {
            VStack(spacing: 9) {
                PhoneMock(color: ink, atTop: atTop)
                SettingsText(label, size: 13.5, weight: 660, color: ink, align: .center)
            }
            .padding(.leading, 10)
            .padding(.top, 14)
            .padding(.trailing, 10)
            .padding(.bottom, 12)
            .frame(maxWidth: .infinity)
            .background(sid.wash, in: shape)
            .overlay { shape.strokeBorder(selected ? sid.accent : sid.accent.opacity(0), lineWidth: selected ? 2.5 : 2) }
            .contentShape(shape)
        }
        .buttonStyle(.plain)
        .animation(.timingCurve(0.25, 0.1, 0.25, 1, duration: 0.2), value: selected)
        .accessibilityAddTraits(selected ? .isSelected : [])
    }
}

/// `.mp`: a 48 x 80 phone outline with the address bar's pill at the top or the bottom and the home bar under it, all at
/// 92 % opacity.
private struct PhoneMock: View {
    let color: Color
    let atTop: Bool

    var body: some View {
        ZStack(alignment: .topLeading) {
            RoundedRectangle(cornerRadius: 11).strokeBorder(color, lineWidth: 2)
            RoundedRectangle(cornerRadius: 2).fill(color.opacity(0.4)).frame(width: 32, height: 4).offset(x: 8, y: 69)
            RoundedRectangle(cornerRadius: 5).fill(color).frame(width: 32, height: 10).offset(x: 8, y: atTop ? 8 : 54)
        }
        .frame(width: 48, height: 80, alignment: .topLeading)
        .opacity(0.92)
        .accessibilityHidden(true)
    }
}
