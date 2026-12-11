import SwiftUI

/// The agent segment counts agent tabs. The app has none yet (the segment opens the agent demo), so it reads 0.
private let AGENT_TABS = 0

/// Glow under the New tab button (`rgba(39,80,214,.32)`): the same blue in every look.
private let GlowBlue = rgba(39, 80, 214, 0.32)

/// The head of the switcher (`.sw-head`): the segments, or the search field, and the round "..." button, which opens the
/// system menu that `menuItems` fills.
struct SwitcherHead<MenuItems: View>: View {
    @Environment(\.sid) private var sid
    let searching: Bool
    @Binding var query: String
    let privateMode: Bool
    let normalCount: Int
    let privateCount: Int
    let onSetPrivate: (Bool) -> Void
    let onOpenAgent: () -> Void
    @ViewBuilder let menuItems: () -> MenuItems

    var body: some View {
        HStack(spacing: 8) {
            if searching {
                SwitcherSearchField(query: $query)
            } else {
                SwitcherSegments(
                    privateMode: privateMode, normalCount: normalCount, privateCount: privateCount,
                    onSetPrivate: onSetPrivate, onOpenAgent: onOpenAgent
                )
            }
            moreMenu
        }
        .padding(.horizontal, 14)
        .padding(.top, 12)
        .padding(.bottom, 6)
    }

    /// The round "..." button and its menu, the system's own (it grows out of the button, as Safari's menus do): a bead of
    /// Liquid Glass on iOS 26, a wash under it before.
    private var moreMenu: some View {
        Menu {
            menuItems()
        } label: {
            SidIcon("dots")
                .frame(width: 44, height: 44)
                .contentShape(Circle())
        }
        .menuOrder(.fixed)
        .sidGlass(Circle(), fallback: sid.wash, interactive: true)
        .accessibilityLabel(t("common_more_options"))
    }
}

/// Tabs, Private and Agent: the system segmented control (Liquid Glass on iOS 26), so it slides, answers a drag and reads
/// to VoiceOver as every iOS app's does. Agent opens its own screen and never stays chosen: the control goes back to the
/// set in front once that screen covers the switcher.
private struct SwitcherSegments: View {
    let privateMode: Bool
    let normalCount: Int
    let privateCount: Int
    let onSetPrivate: (Bool) -> Void
    let onOpenAgent: () -> Void

    private enum Choice: Hashable { case tabs, privateTabs, agent }

    @State private var choice: Choice

    init(
        privateMode: Bool, normalCount: Int, privateCount: Int,
        onSetPrivate: @escaping (Bool) -> Void, onOpenAgent: @escaping () -> Void
    ) {
        self.privateMode = privateMode
        self.normalCount = normalCount
        self.privateCount = privateCount
        self.onSetPrivate = onSetPrivate
        self.onOpenAgent = onOpenAgent
        _choice = State(initialValue: privateMode ? .privateTabs : .tabs)
    }

    private var shown: Choice { privateMode ? .privateTabs : .tabs }

    var body: some View {
        Picker(t("ios_tabs_title"), selection: $choice) {
            Text(t("tabs_switch_regular", normalCount)).tag(Choice.tabs)
            Text(t("tabs_switch_private", privateCount)).tag(Choice.privateTabs)
            Text(t("switcher_agent_count", AGENT_TABS)).tag(Choice.agent)
        }
        .pickerStyle(.segmented)
        .labelsHidden()
        .controlSize(.large)
        .frame(maxWidth: .infinity)
        .onChange(of: privateMode) { _, _ in choice = shown }
        .onChange(of: choice) { _, now in
            switch now {
            case .tabs: if privateMode { onSetPrivate(false) }
            case .privateTabs: if !privateMode { onSetPrivate(true) }
            case .agent:
                onOpenAgent()
                // Back to the set in front, under the agent screen once it has risen over the switcher.
                let back = shown
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.45) { choice = back }
            }
        }
    }
}

/// The search field that takes the place of the segments (`.lib-search`, 40 high): it filters the cards as one types.
private struct SwitcherSearchField: View {
    @Environment(\.sid) private var sid
    @Binding var query: String
    @FocusState private var focused: Bool

    var body: some View {
        let hint = t("switcher_search_tabs")
        HStack(spacing: 8) {
            SidIcon("search", size: 18, tint: sid.muted)
            TextField(hint, text: $query, prompt: Text(hint).foregroundColor(sid.muted))
                .font(agFont(16))
                .foregroundStyle(sid.ink)
                .tint(sid.ink)
                .focused($focused)
                .submitLabel(.search)
                .onSubmit { focused = false }
                .autocorrectionDisabled()
                .textInputAutocapitalization(.never)
        }
        .padding(.horizontal, 14)
        .frame(height: 40)
        .sidGlass(Capsule(), fallback: sid.wash, interactive: false)
        .onAppear { DispatchQueue.main.async { focused = true } }
    }
}

/// The foot of the switcher (`.sw-foot`): search on the left, New tab in the middle, Done on the right, over a fade into
/// the background so that cards slide under it. It sits on the bottom of the safe area, and the fade goes on to the
/// bottom of the screen. Only its buttons take touches.
struct SwitcherFoot: View {
    @Environment(\.sid) private var sid
    let privateMode: Bool
    let onSearch: () -> Void
    let onNewTab: () -> Void
    let onDone: () -> Void

    var body: some View {
        HStack(spacing: 0) {
            SwitcherFootButton(description: t("switcher_search_tabs"), action: onSearch) {
                SidIcon("search", size: 22, tint: sid.accent)
            }
            Spacer(minLength: 0)
            SwitcherNewTab(privateMode: privateMode, action: onNewTab)
            Spacer(minLength: 0)
            SwitcherFootButton(description: nil, action: onDone) {
                SwitcherText(t("common_done"), size: 14, weight: 680, color: sid.accent, maxLines: 1)
            }
        }
        .padding(.horizontal, 14)
        .frame(maxWidth: 720)
        .padding(.top, SwitcherFootMetrics.top)
        .padding(.bottom, SwitcherFootMetrics.below)
        .frame(maxWidth: .infinity)
        .background {
            LinearGradient(
                stops: [
                    .init(color: sid.bg.opacity(0), location: 0),
                    .init(color: sid.bg, location: 0.42),
                    .init(color: sid.bg, location: 1),
                ],
                startPoint: .top, endPoint: .bottom
            )
            .ignoresSafeArea(.container, edges: .bottom)
            .allowsHitTesting(false)
        }
    }
}

/// A quiet button of the foot (`.sw-txt`): at least 64 wide, 46 high, fills on a press. `description` is what a screen
/// reader says for a button that shows only an icon.
private struct SwitcherFootButton<Label: View>: View {
    @Environment(\.sid) private var sid
    let description: String?
    let action: () -> Void
    @ViewBuilder let label: () -> Label

    var body: some View {
        let button = Button(action: action) {
            label()
                .padding(.horizontal, 14)
                .frame(minWidth: 64, minHeight: 46)
        }
        .buttonStyle(SwitcherPress(shape: Capsule(), pressed: sid.pill.unlessLiquid))
        .sidGlass(Capsule(), fallback: .clear, interactive: true)
        if let description {
            button.accessibilityLabel(description)
        } else {
            button
        }
    }
}

/// The big New tab button (`.fab`): the accent colour with a blue glow, a little smaller while pressed.
private struct SwitcherNewTab: View {
    @Environment(\.sid) private var sid
    let privateMode: Bool
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            HStack(spacing: 8) {
                SidIcon("plus", size: 22, tint: sid.onAccent)
                SwitcherText(
                    t(privateMode ? "common_new_private_tab" : "common_new_tab"),
                    size: 14, weight: 720, color: sid.onAccent, maxLines: 1
                )
            }
            .padding(.leading, 18)
            .padding(.trailing, 24)
            .frame(height: SwitcherFootMetrics.button)
            .background {
                if !SidGlassSystem.isLiquid { Capsule().fill(sid.accent).agShadow(GlowBlue, blur: 24, y: 10) }
            }
            // iOS 26: a button of glass tinted with the accent colour
            .sidGlass(Capsule(), fallback: .clear, tint: sid.accent.opacity(0.9), interactive: true)
            .contentShape(Capsule())
        }
        .buttonStyle(SwitcherLift())
        .accessibilityHint(privateMode ? t("ios_tabs_new_private_hint") : "")
    }
}
