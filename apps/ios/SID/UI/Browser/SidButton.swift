import SwiftUI

/// What a press does to Sid's button: it shrinks a little (`.sid-btn:active`).
private struct SidPress: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .scaleEffect(configuration.isPressed ? 0.92 : 1)
            .animation(.chromeEase(0.16), value: configuration.isPressed)
    }
}

/// Sid's button at the right of the address pill (`.sid-btn`): a 48 pt circle in the pill's colour with the Sid mark in
/// the brand colour. For now it only opens the agent home.
struct SidButton: View {
    @Environment(\.sid) private var sid
    let onClick: () -> Void

    var body: some View {
        Button(action: onClick) {
            SidMark(width: 19, tint: sid.brand)
                .frame(width: 48, height: 48)
                .background(Circle().fill(sid.pillSolid))
                .contentShape(Circle())
        }
        .buttonStyle(SidPress())
        .accessibilityLabel(t("chrome_sid_button"))
    }
}
