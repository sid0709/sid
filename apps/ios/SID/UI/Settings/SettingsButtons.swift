import SwiftUI

// The design's buttons: the round one of a header (`.ic-btn`), the wide one (`.btn`), the small one at the end of a row
// (`.chip-btn`) and the plain accent text (`.sw-txt`).

/// A button that shows `pressed` in place of `fill` while a finger is on it (the design's `:active`) and has no other
/// look of its own, so no system highlight shows.
struct SettingsPress<S: Shape>: ButtonStyle {
    let shape: S
    let fill: Color
    let pressed: Color

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .background(configuration.isPressed ? pressed : fill, in: shape)
            .contentShape(shape)
    }
}

/// What a pressed `.btn` does: `filter: brightness(.94)`, the whole button 6 % darker.
private struct SettingsDarken: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label.colorMultiply(configuration.isPressed ? Color(white: 0.94) : .white)
    }
}

/// An icon turning round once in 0.8 s, the design's `.spin`: something is being done.
struct SettingsSpinner: View {
    @Environment(\.sid) private var sid
    var size: CGFloat = 24
    var tint: Color?

    var body: some View {
        TimelineView(.animation) { context in
            let turn = context.date.timeIntervalSinceReferenceDate.truncatingRemainder(dividingBy: 0.8) / 0.8
            SidIcon("reload", size: size, tint: tint ?? sid.accent)
                .rotationEffect(.degrees(turn * 360))
        }
    }
}

/// `.ic-btn`: a 44 pt round button on the wash colour, the pill colour while pressed.
struct SettingsRoundButton: View {
    @Environment(\.sid) private var sid
    let icon: String
    let description: String
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            SidIcon(icon, size: 24)
                .frame(width: 44, height: 44)
        }
        .buttonStyle(SettingsPress(shape: Circle(), fill: sid.wash.unlessLiquid, pressed: sid.pill.unlessLiquid))
        .sidGlass(Circle(), fallback: .clear, interactive: true)
        .accessibilityLabel(description)
    }
}

/// `.btn`: a 50 pt tall button across the page, bold, with an optional `icon` in front (turning when `spinning`). It is
/// dimmed when not `enabled` and a little darker while pressed.
struct SettingsButton: View {
    /// How the button looks: on the wash colour, filled with the accent colour, or on the wash with red text.
    enum Look { case plain, primary, danger }

    @Environment(\.sid) private var sid
    private let text: String
    private let look: Look
    private let icon: String?
    private let spinning: Bool
    private let enabled: Bool
    private let action: () -> Void

    init(
        _ text: String,
        look: Look = .plain,
        icon: String? = nil,
        spinning: Bool = false,
        enabled: Bool = true,
        action: @escaping () -> Void
    ) {
        self.text = text
        self.look = look
        self.icon = icon
        self.spinning = spinning
        self.enabled = enabled
        self.action = action
    }

    private var ink: Color {
        switch look {
        case .plain: return sid.ink
        case .primary: return sid.onAccent
        case .danger: return sid.danger
        }
    }

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 15)
        Button(action: action) {
            HStack(spacing: 8) {
                if let icon {
                    if spinning { SettingsSpinner(tint: ink) } else { SidIcon(icon, tint: ink) }
                }
                SettingsText(text, size: 14, weight: 700, color: ink, maxLines: 1)
            }
            .frame(maxWidth: .infinity)
            .frame(height: 50)
            .background { if !SidGlassSystem.isLiquid { shape.fill(look == .primary ? sid.accent : sid.wash) } }
            .contentShape(shape)
        }
        .buttonStyle(SettingsDarken())
        .sidGlass(shape, fallback: .clear, tint: look == .primary ? sid.accent.opacity(0.9) : nil, interactive: true)
        .disabled(!enabled)
        .opacity(enabled ? 1 : 0.4)
    }
}

/// `.chip-btn`: a small 34 pt pill in the accent colour at the end of a row. `description` is what VoiceOver says
/// instead of the word on it, when that is not enough.
struct SettingsChip: View {
    @Environment(\.sid) private var sid
    let text: String
    var description: String?
    var enabled = true
    let action: () -> Void

    init(_ text: String, description: String? = nil, enabled: Bool = true, action: @escaping () -> Void) {
        self.text = text
        self.description = description
        self.enabled = enabled
        self.action = action
    }

    var body: some View {
        Button(action: action) {
            SettingsText(text, size: 13, weight: 650, color: sid.accent, maxLines: 1)
                .padding(.horizontal, 12)
                .frame(height: 34)
        }
        .buttonStyle(SettingsPress(shape: Capsule(), fill: sid.wash.unlessLiquid, pressed: sid.pill.unlessLiquid))
        .sidGlass(Capsule(), fallback: .clear, interactive: true)
        .disabled(!enabled)
        .opacity(enabled ? 1 : 0.4)
        .accessibilityLabel(description ?? text)
    }
}

/// `.sw-txt`: accent coloured bold text on a pill that shows the pill colour while pressed.
struct SettingsTextButton: View {
    @Environment(\.sid) private var sid
    let text: String
    var enabled = true
    let action: () -> Void

    init(_ text: String, enabled: Bool = true, action: @escaping () -> Void) {
        self.text = text
        self.enabled = enabled
        self.action = action
    }

    var body: some View {
        Button(action: action) {
            SettingsText(text, size: 14, weight: 680, color: sid.accent, maxLines: 1)
                .padding(.horizontal, 14)
                .frame(minWidth: 64, minHeight: 46)
        }
        .buttonStyle(SettingsPress(shape: Capsule(), fill: Color.clear, pressed: sid.pill))
        .disabled(!enabled)
        .opacity(enabled ? 1 : 0.4)
    }
}
