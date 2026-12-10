import SwiftUI

/// What a press does to Sid's button: it shrinks a little (`.sid-btn:active`).
private struct SidPress: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .scaleEffect(configuration.isPressed ? 0.92 : 1)
            .animation(.chromeEase(0.16), value: configuration.isPressed)
    }
}

/// Sid's button at the right of the address pill (`.sid-btn`): a 48 pt circle in the pill's colour with the Sid mark in the
/// brand colour. A tap raises or lowers Sid's page chat, and while the chat is up the circle takes a brand tint
/// (`aria-pressed`). A long press opens the quick menu (`aiQuickMenu`): pick an area with the lasso, summarize the page,
/// ask by voice, the agent home, a new tab. The system's own menu draws it, so it is Liquid Glass where the system has it.
struct SidButton: View {
    @Environment(\.sid) private var sid
    @EnvironmentObject private var model: SidModel
    @EnvironmentObject private var store: BrowserStore

    var body: some View {
        Menu {
            Button { model.startLasso() } label: { Label(t("sid_menu_lasso"), systemImage: "lasso") }
            Button { model.summarize() } label: { Label(t("sid_menu_summary"), systemImage: "text.alignleft") }
                .disabled(!model.onPage)
            Button { model.show(focus: true) } label: { Label(t("sid_menu_voice"), systemImage: "mic") }
            Button { model.onAgentHome() } label: { Label(t("sid_menu_agent"), systemImage: "point.topleft.down.to.point.bottomright.curvepath") }
            Divider()
            Button { store.openTab() } label: { Label(t("common_new_tab"), systemImage: "plus") }
        } label: {
            SidMark(width: 19, tint: sid.brand)
                .frame(width: 48, height: 48)
                .sidGlass(Circle(), fallback: model.open ? sid.brand.opacity(0.2) : sid.pillSolid, tint: model.open ? sid.brand.opacity(0.35) : nil)
                .animation(.easeInOut(duration: 0.25), value: model.open)
                .contentShape(Circle())
        } primaryAction: {
            model.toggle()
        }
        .buttonStyle(SidPress())
        .accessibilityLabel(t("chrome_sid_button"))
        .accessibilityAddTraits(model.open ? .isSelected : [])
    }
}
