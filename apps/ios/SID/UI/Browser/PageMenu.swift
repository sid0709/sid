import SwiftUI

/// The menu behind the "..." button: quick actions, tabs, the library, what can be done to the page in front.
struct PageMenu: View {
    @EnvironmentObject private var store: BrowserStore
    @Environment(\.dismiss) private var dismiss
    /// Runs after the menu has closed (a sheet cannot open while this one is still up).
    let then: (@escaping () -> Void) -> Void
    let onBookmark: () -> Void
    let onSendToDevice: () -> Void
    let onTextSize: () -> Void

    var body: some View {
        let tab = store.state.active
        let address = tab?.address ?? ""
        let onPage = tab != nil && isWebPage(address: address)
        let _ = store.libraryVersion
        let _ = store.settingsVersion
        NavigationStack {
            List {
                Section {
                    quickActions(tab: tab, onPage: onPage, address: address)
                }
                Section {
                    row("plus.square", t("common_new_tab")) { act { store.openTab("", inPrivate: false) } }
                    row("eyeglasses", t("common_new_private_tab")) { act { store.openTab("", inPrivate: true) } }
                }
                Section {
                    row("book", t("menu_bookmarks")) { open(.bookmarks) }
                    row("clock", t("menu_history")) { open(.history) }
                    row("list.bullet", t("menu_reading_list")) { open(.readingList) }
                    row("arrow.down.circle", t("menu_downloads")) { open(.downloads) }
                    if syncEnabled() && !store.state.privateMode { row("laptopcomputer.and.iphone", t("menu_other_devices")) { open(.remoteTabs) } }
                }
                if onPage {
                    Section {
                        row("text.badge.plus", t("menu_add_reading_list")) { act { store.addToReadingList() } }
                        row("magnifyingglass", t("menu_find")) { act { store.openFind() } }
                        Button { then(onTextSize); dismiss() } label: {
                            HStack {
                                Label(t("menu_text_size"), systemImage: "textformat.size")
                                Spacer()
                                Text(t("menu_percent", Int(store.library.textSize(address: address)))).foregroundStyle(.secondary)
                            }
                        }
                        Toggle(isOn: Binding(
                            get: { store.library.usesDesktopSite(address: address) },
                            set: { _ in store.toggleDesktopSite(); dismiss() }
                        )) { Label(t("menu_desktop_site"), systemImage: "desktopcomputer") }
                        shieldsToggle(address: address)
                        row("safari", t("ios_menu_open_in_safari")) { act { store.openInSafari() } }
                        if syncEnabled() && !store.state.privateMode {
                            row("paperplane", t("menu_send_to_device")) { then(onSendToDevice); dismiss() }
                        }
                    }
                }
                Section {
                    row("gearshape", t("menu_settings")) { open(.settings) }
                }
            }
            .navigationTitle(t("browser_menu"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) { Button(t("common_done")) { dismiss() } }
            }
        }
        .presentationDetents([.medium, .large])
    }

    private func quickActions(tab: MobileTab?, onPage: Bool, address: String) -> some View {
        let bookmarked = onPage && store.library.isBookmarked(address: address)
        return HStack {
            quick(
                "chevron.right", t("browser_forward"), enabled: tab?.canGoForward == true
            ) { act { store.goForward() } }
            quick(
                tab?.loading == true ? "xmark" : "arrow.clockwise",
                tab?.loading == true ? t("browser_stop") : t("browser_reload"), enabled: onPage
            ) { act { store.reloadOrStop() } }
            quick(
                bookmarked ? "star.fill" : "star",
                bookmarked ? t("menu_edit_bookmark") : t("menu_add_bookmark"), enabled: onPage
            ) { then(onBookmark); dismiss() }
            quick("square.and.arrow.up", t("common_share"), enabled: onPage) { act { store.sharePage() } }
        }
        .buttonStyle(.borderless)
    }

    private func quick(_ symbol: String, _ label: String, enabled: Bool, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            VStack(spacing: 4) {
                Image(systemName: symbol).font(.title3)
                Text(label).font(.caption2).multilineTextAlignment(.center).lineLimit(2)
            }
            .frame(maxWidth: .infinity, minHeight: 56)
            .contentShape(Rectangle())
        }
        .disabled(!enabled)
    }

    @ViewBuilder
    private func shieldsToggle(address: String) -> some View {
        let shieldsOn = store.shields.enabled()
        Toggle(isOn: Binding(
            get: { store.shields.blockingFor(address: address) },
            set: { on in
                store.setSiteBlocking(address, blocks: on)
                dismiss()
            }
        )) {
            VStack(alignment: .leading, spacing: 2) {
                Label(t("menu_shields_site"), systemImage: "shield.lefthalf.filled")
                if !shieldsOn { Text(t("menu_shields_off_global")).font(.caption).foregroundStyle(.secondary) }
            }
        }
        .disabled(!shieldsOn)
    }

    private func row(_ symbol: String, _ title: String, action: @escaping () -> Void) -> some View {
        Button(action: action) { Label(title, systemImage: symbol) }
            .foregroundStyle(.primary)
    }

    /// Does something to the page and closes the menu.
    private func act(_ action: @escaping () -> Void) {
        dismiss()
        then(action)
    }

    private func open(_ overlay: Overlay) {
        dismiss()
        then { store.overlay = overlay }
    }
}

/// A choice of text size for the site in front (the steps come from the bridge).
struct TextSizeSheet: View {
    @EnvironmentObject private var store: BrowserStore
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        let address = store.state.active?.address ?? ""
        let current = store.library.textSize(address: address)
        NavigationStack {
            List(textSizes(), id: \.self) { size in
                Button {
                    store.setTextSize(size)
                    dismiss()
                } label: {
                    HStack {
                        Text(t("menu_percent", Int(size)))
                        Spacer()
                        if size == current { Image(systemName: "checkmark").foregroundStyle(Color.accentColor) }
                    }
                }
                .foregroundStyle(.primary)
                .accessibilityAddTraits(size == current ? .isSelected : [])
            }
            .navigationTitle(t("menu_text_size"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .confirmationAction) { Button(t("common_done")) { dismiss() } } }
        }
        .presentationDetents([.medium])
    }
}
