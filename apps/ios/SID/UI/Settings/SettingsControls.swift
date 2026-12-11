import SwiftUI

// The controls of Settings that are not rows. The segmented control and the stepper are the system's own (a
// UISegmentedControl, and Liquid Glass buttons on iOS 26), so they move and read to VoiceOver as every iOS app's do;
// switch rows use the system Toggle. Only colours come from the design. The address bar picker (`.bp`) stays drawn.

/// The system segmented control (Liquid Glass on iOS 26). One choice is always on.
struct SettingsSegmented<Value: Hashable>: View {
    let options: [(value: Value, label: String)]
    let selected: Value
    let onSelect: (Value) -> Void

    var body: some View {
        Picker("", selection: Binding(get: { selected }, set: { onSelect($0) })) {
            ForEach(options.indices, id: \.self) { index in
                Text(options[index].label).tag(options[index].value)
            }
        }
        .pickerStyle(.segmented)
        .labelsHidden()
        .controlSize(.large)
        .frame(maxWidth: .infinity)
    }
}

/// A smaller button, the value, a larger button: round Liquid Glass buttons that blend as one piece of glass on iOS 26,
/// the system's bordered buttons before. A button whose action is nil is at its end and is disabled.
struct SettingsStepper: View {
    let value: String
    let smallerLabel: String
    let smallerDescription: String
    let onSmaller: (() -> Void)?
    let largerLabel: String
    let largerDescription: String
    let onLarger: (() -> Void)?

    var body: some View {
        SidGlassGroup(spacing: 8) {
            HStack(spacing: 6) {
                StepButton(label: smallerLabel, description: smallerDescription, action: onSmaller)
                SettingsText(value, size: 15.5, weight: 700, align: .center, tabular: true)
                    .frame(minWidth: 40)
                    .contentTransition(.numericText())
                    .animation(.snappy, value: value)
                StepButton(label: largerLabel, description: largerDescription, action: onLarger)
            }
        }
        .sensoryFeedback(.selection, trigger: value)
    }
}

private struct StepButton: View {
    @Environment(\.sid) private var sid
    let label: String
    let description: String
    let action: (() -> Void)?

    var body: some View {
        Button { action?() } label: {
            Text(label)
                .font(.system(size: 15, weight: .bold))
                .foregroundStyle(sid.ink)
                .frame(width: 30, height: 30)
        }
        .nativeStepStyle()
        .buttonBorderShape(.circle)
        .controlSize(.regular)
        .disabled(action == nil)
        .accessibilityLabel(description)
    }
}

private extension View {
    /// Liquid Glass on iOS 26, the system's bordered button before.
    @ViewBuilder
    func nativeStepStyle() -> some View {
        if #available(iOS 26, *) {
            buttonStyle(.glass)
        } else {
            buttonStyle(.bordered)
        }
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
