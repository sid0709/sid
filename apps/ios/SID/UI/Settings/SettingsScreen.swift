import SwiftUI

/// The pages of Settings, in the order they are listed.
enum SettingsSection: CaseIterable, Hashable {
    case account, search, appearance, privacy, shields, proxy, permissions, agent, defaultBrowser, about

    var title: String {
        switch self {
        case .account: return t("sync_account")
        case .search: return t("settings_section_search")
        case .appearance: return t("settings_section_appearance")
        case .privacy: return t("settings_section_privacy")
        case .shields: return t("settings_section_shields")
        case .proxy: return t("ios_proxy_title")
        case .permissions: return t("settings_section_permissions")
        case .agent: return t("ios_agent_settings_title")
        case .defaultBrowser: return t("settings_section_default_browser")
        case .about: return t("settings_section_about")
        }
    }
}

/// Settings, drawn as the design's settings sheet: a page on the background colour with the title and a close button on
/// top and the pages as rows on a card. On a narrow screen the list of pages is replaced by the page that is opened (the
/// back button, or a swipe from the left edge, returns to the list first, then Close leaves); from 600 pt wide the list
/// stays at the left and the page is shown beside it. `onOpen` is for a page that opens a web address (the tabs received
/// on the account page). The screen paints the whole screen and keeps its content out of the notch and the gesture bar
/// itself, whatever its host does with the safe area; it closes by clearing `store.overlay`.
struct SettingsScreen: View {
    let onOpen: (String) -> Void
    @EnvironmentObject private var store: BrowserStore
    @Environment(\.sid) private var sid
    @State private var openSection: SettingsSection?
    @State private var message: SettingsMessage?
    @State private var sheet: SettingsSheet?
    @State private var clearHistory = true
    @State private var clearSiteData = true
    @State private var clearCache = true
    @State private var clearing = false

    /// The pages that are listed: the account is left out of a private tab and when sync is not built in.
    private var sections: [SettingsSection] {
        SettingsSection.allCases.filter { $0 != .account || (syncEnabled() && !store.state.privateMode) }
    }

    var body: some View {
        let open = openSection.flatMap { sections.contains($0) ? $0 : nil }
        GeometryReader { screen in
            let wide = screen.size.width >= 600
            // Read again whenever the screen's size changes (the device is turned), not only when the page is redrawn.
            let insets = windowInsets()
            ZStack(alignment: .bottom) {
                sid.bg
                VStack(spacing: 0) {
                    header(back: wide ? nil : open)
                    if wide {
                        twoPane(shown: open ?? .search)
                    } else {
                        singlePane(open: open)
                    }
                }
                .padding(.top, insets.top)
                .padding(.leading, insets.leading)
                .padding(.trailing, insets.trailing)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                SettingsToast(message: message) { message = nil }
                    .padding(.horizontal, 14)
                    .padding(.bottom, max(insets.bottom, 8) + 24)
            }
            .accessibilityAction(.escape) {
                if open != nil && !wide { openSection = nil } else { close() }
            }
            .sidSheet(isPresented: presented(.clearData), label: t("settings_clear_dialog_title")) {
                ClearDataSheet(
                    history: $clearHistory, siteData: $clearSiteData, cache: $clearCache,
                    onClear: clearData, onCancel: { sheet = nil }
                )
            }
            .sidSheet(isPresented: presented(.resetPermissions), label: t("settings_permissions_reset_all_title")) {
                ResetPermissionsSheet(onReset: resetPermissions, onCancel: { sheet = nil })
            }
            .recoveryKeySheet(account: store.account)
        }
        .ignoresSafeArea(.container)
        .onAppear {
            if let section = store.settingsSection {
                openSection = section
                store.settingsSection = nil
            }
        }
    }

    // MARK: Header and panes

    @ViewBuilder
    private func header(back open: SettingsSection?) -> some View {
        if let open {
            SettingsHeader(
                title: open.title,
                leading: { SettingsRoundButton(icon: "back", description: t("common_back")) { openSection = nil } }
            )
        } else {
            SettingsHeader(
                title: t("settings_title"),
                actions: { SettingsRoundButton(icon: "x", description: t("common_close"), action: close) }
            )
        }
    }

    private func singlePane(open: SettingsSection?) -> some View {
        SettingsBody {
            if let open {
                content(of: open)
            } else {
                SettingsHome(
                    sections: sections, clearing: clearing, onOpenSection: { openSection = $0 },
                    onClearData: { ask(.clearData) }, onMessage: { message = SettingsMessage(text: $0) })
            }
        }
        .id(open)
        .simultaneousGesture(backSwipe, including: open == nil ? .none : .all)
    }

    private func twoPane(shown: SettingsSection) -> some View {
        HStack(spacing: 0) {
            SettingsBody { list(selected: shown, inPane: true) }
                .frame(width: 320)
            Rectangle().fill(sid.line).frame(width: 1)
            SettingsBody {
                SettingsText(shown.title, size: 20, weight: 700, spacing: -0.02)
                    .padding(.leading, 8)
                    .padding(.top, 8)
                    .padding(.bottom, 14)
                    .accessibilityAddTraits(.isHeader)
                content(of: shown)
            }
            .id(shown)
        }
    }

    private func list(selected: SettingsSection?, inPane: Bool) -> some View {
        SettingsSectionList(sections: sections, selected: selected, inPane: inPane) { openSection = $0 }
    }

    private func content(of section: SettingsSection) -> some View {
        SettingsSectionContent(
            section: section, clearing: clearing,
            onOpenSection: { openSection = $0 }, onAsk: ask, onOpenAddress: onOpen
        )
    }

    /// A swipe from the left edge goes back from a page to the list, as the pushed pages of a navigation stack do.
    private var backSwipe: some Gesture {
        DragGesture(minimumDistance: 20).onEnded { drag in
            if drag.startLocation.x < 28, drag.translation.width > 70, abs(drag.translation.height) < 60 {
                openSection = nil
            }
        }
    }

    // MARK: What the sheets and the buttons do

    private func presented(_ kind: SettingsSheet) -> Binding<Bool> {
        Binding(get: { sheet == kind }, set: { if !$0 && sheet == kind { sheet = nil } })
    }

    private func ask(_ kind: SettingsSheet) {
        if kind == .clearData {
            clearHistory = true
            clearSiteData = true
            clearCache = true
        }
        sheet = kind
    }

    private func clearData() {
        let (history, siteData, cache) = (clearHistory, clearSiteData, clearCache)
        sheet = nil
        clearing = true
        Task { @MainActor in
            await store.clearBrowsingData(history: history, siteData: siteData, cache: cache)
            clearing = false
            message = SettingsMessage(text: t("settings_clear_done"))
        }
    }

    private func resetPermissions() {
        sheet = nil
        store.library.resetSitePermissions()
        store.libraryChanged()
    }

    /// Leaves Settings: the screen's host slides it away when the overlay is cleared.
    private func close() {
        withAnimation(.agEase(0.44)) { store.overlay = nil }
    }
}
