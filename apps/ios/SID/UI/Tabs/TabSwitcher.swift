import SwiftUI

/// All the open tabs of one set (regular or private) as cards.
struct TabSwitcher: View {
    @EnvironmentObject private var store: BrowserStore
    let onClose: () -> Void
    @State private var confirmCloseAll = false
    @State private var showAgent = false

    private let columns = [GridItem(.adaptive(minimum: 160), spacing: 14)]

    var body: some View {
        let state = store.state
        NavigationStack {
            VStack(spacing: 0) {
                // 0 regular, 1 private, 2 agent: the agent segment opens its own screen and never stays selected
                Picker("", selection: Binding(
                    get: { state.privateMode ? 1 : 0 },
                    set: { if $0 == 2 { showAgent = true } else { store.setPrivateMode($0 == 1) } }
                )) {
                    Text(t("tabs_switch_regular", Int(state.normalCount))).tag(0)
                    Text(t("tabs_switch_private", Int(state.privateCount))).tag(1)
                    Text(t("tabs_switch_agent")).tag(2)
                }
                .pickerStyle(.segmented)
                .padding(.horizontal, 16)
                .padding(.vertical, 8)
                if state.tabs.isEmpty {
                    ContentUnavailableView(
                        t("tabs_empty_private_title"), systemImage: "eyeglasses",
                        description: Text(t("tabs_empty_private_message"))
                    )
                } else {
                    ScrollView {
                        LazyVGrid(columns: columns, spacing: 14) {
                            ForEach(state.tabs, id: \.id) { tab in
                                TabCard(
                                    tab: tab,
                                    selected: tab.id == state.active?.id,
                                    preview: store.previews[tab.id],
                                    onSelect: { select(tab.id) },
                                    onClose: { store.closeTab(tab.id) },
                                    onMoveToStart: { moveToStart(tab.id) },
                                    onDuplicate: { store.duplicateTab(tab.id) }
                                )
                            }
                        }
                        .padding(16)
                    }
                }
            }
            .background(Color(.systemBackground))
            .navigationTitle(t("ios_tabs_title"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarLeading) {
                    Menu {
                        Button(role: .destructive) { confirmCloseAll = true } label: {
                            Label(t("tabs_close_all"), systemImage: "xmark.square")
                        }
                        .disabled(state.tabs.isEmpty)
                        if store.browser.canReopenClosed() {
                            Section {
                                ForEach(store.browser.recentlyClosed().prefix(8), id: \.index) { closed in
                                    Button {
                                        store.reopenClosedTab(index: closed.index)
                                        onClose()
                                    } label: {
                                        Label(closed.title.isEmpty ? closed.address : closed.title, systemImage: "arrow.uturn.backward")
                                    }
                                }
                            } header: { Text(t("tabs_reopen_closed")) }
                        }
                    } label: {
                        Image(systemName: "ellipsis.circle")
                    }
                    .accessibilityLabel(t("common_more_options"))
                }
                ToolbarItem(placement: .principal) {
                    Button { store.openTab("", inPrivate: state.privateMode) } label: {
                        Image(systemName: "plus").font(.headline)
                    }
                    .accessibilityLabel(state.privateMode ? t("common_new_private_tab") : t("common_new_tab"))
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button(t("common_done"), action: onClose)
                }
            }
            .confirmationDialog(
                state.privateMode ? t("tabs_close_all_private_title") : t("tabs_close_all_title"),
                isPresented: $confirmCloseAll, titleVisibility: .visible
            ) {
                Button(t("tabs_close_all"), role: .destructive) { store.closeAllTabs() }
            } message: {
                Text(tplural(
                    state.privateMode ? "tabs_close_all_private_message" : "tabs_close_all_message", state.tabs.count
                ))
            }
            .fullScreenCover(isPresented: $showAgent) {
                AgentDemoView(scene: .home, onClose: { showAgent = false })
            }
        }
    }

    private func select(_ id: UInt64) {
        store.selectTab(id)
        onClose()
    }

    private func moveToStart(_ id: UInt64) {
        guard let first = store.state.tabs.first, first.id != id else { return }
        store.moveTab(id, before: first.id)
    }
}
