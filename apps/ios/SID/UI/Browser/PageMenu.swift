import SwiftUI

/// What the menu's sheet shows: the menu, the site info it opens from its shield, or the share sheet its Share tile opens.
private enum MenuPage { case menu, site, share }

/// One tile of the menu's grid: what it looks like and what it does.
private struct MenuTile {
    let icon: String
    let label: String
    var on = false
    var enabled = true
    var toggle = false
    let action: () -> Void
}

/// The menu behind the "..." button, as the design draws it: the page and its site info on top, a grid of page actions,
/// the text size, then the tabs and the library; what the design has no place for (other devices, open in Safari, send to
/// a device) follows in a group of its own. Share and site info replace the menu inside the same sheet. Put it at the root
/// of the screen while the menu is up; `onDismiss` is called once it has slid away.
struct PageMenu: View {
    @State private var page = MenuPage.menu
    let onDismiss: () -> Void
    let onBookmark: () -> Void
    let onSendToDevice: () -> Void
    let onTextSize: () -> Void

    init(onDismiss: @escaping () -> Void, onBookmark: @escaping () -> Void, onSendToDevice: @escaping () -> Void, onTextSize: @escaping () -> Void) {
        self.onDismiss = onDismiss
        self.onBookmark = onBookmark
        self.onSendToDevice = onSendToDevice
        self.onTextSize = onTextSize
    }

    var body: some View {
        SidSheet(onDismiss: onDismiss, label: label) {
            MenuPages(page: $page, onBookmark: onBookmark, onSendToDevice: onSendToDevice, onTextSize: onTextSize)
        }
    }

    private var label: String {
        switch page {
        case .menu: return t("browser_menu")
        case .site: return t("sheets_menu_site_info")
        case .share: return t("link_share_link")
        }
    }
}

/// The pages of the menu's sheet, one at a time, faded into each other.
private struct MenuPages: View {
    @EnvironmentObject private var store: BrowserStore
    @Binding var page: MenuPage
    let onBookmark: () -> Void
    let onSendToDevice: () -> Void
    let onTextSize: () -> Void

    var body: some View {
        ZStack(alignment: .top) {
            switch page {
            case .menu:
                MenuBody(show: { page = $0 }, onBookmark: onBookmark, onSendToDevice: onSendToDevice, onTextSize: onTextSize)
                    .transition(.opacity)
            case .site:
                VStack(spacing: 0) { SiteInfoSheetBody() }
                    .transition(.opacity)
            case .share:
                shareBody.transition(.opacity)
            }
        }
        .animation(.cssEase(0.18), value: page)
    }

    private var shareBody: some View {
        let tab = store.state.active
        return VStack(spacing: 0) {
            ShareSheetBody(
                title: tab?.title ?? "",
                address: tab?.address ?? "",
                onCopy: { if let tab { store.copyLink(tab.address) } },
                onShare: { store.sharePage() },
                onSendToDevice: !store.state.privateMode && syncEnabled() ? onSendToDevice : nil
            )
        }
    }
}

private struct MenuBody: View {
    @EnvironmentObject private var store: BrowserStore
    @Environment(\.sid) private var sid
    @Environment(\.sheetDismiss) private var dismiss
    let show: (MenuPage) -> Void
    let onBookmark: () -> Void
    let onSendToDevice: () -> Void
    let onTextSize: () -> Void

    var body: some View {
        let tab = store.state.active
        let address = tab?.address ?? ""
        let onPage = tab != nil && isWebPage(address: address)
        let blocking = onPage && store.shields.blockingFor(address: address)
        let startPage = tab == nil || tab?.isStartPage == true
        let host = onPage ? (displayHost(address: address).isEmpty ? address : displayHost(address: address)) : ""
        let title = tab?.title ?? ""
        let sync = !store.state.privateMode && syncEnabled()
        VStack(spacing: 0) {
            SheetHeader(
                title: startPage ? t("tabs_new_tab_title") : (title.isEmpty ? (host.isEmpty ? address : host) : title),
                subtitle: startPage ? t("app_name") : (host.isEmpty ? nil : host),
                leading: { SiteFav(host: host) },
                trailing: {
                    if onPage {
                        SheetChip(icon: blocking ? "shield" : "shield-off", description: t("sheets_menu_site_info")) { show(.site) }
                    }
                }
            )
            tileGrid(tab: tab, address: address, onPage: onPage, blocking: blocking)
            SheetList { textSizeRow(address: address, onPage: onPage) }
                .padding(.top, 12)
            ReadingToolsMenuGroup(onPage: onPage)
            PageToolsMenuGroup(onPage: onPage)
            PageWatchMenuGroup(onPage: onPage)
            ExtensionsMenuGroup(onPage: onPage)
            InputMenuGroup()
            SheetList { tabAndLibraryRows }
                .padding(.top, 12)
            if sync || onPage {
                SheetList {
                    if sync {
                        SheetRow(t("menu_other_devices"), icon: "phone", action: { open(.remoteTabs) }) { SheetChevron() }
                    }
                    if onPage {
                        SheetRow(t("ios_menu_open_in_safari"), icon: "ext") {
                            dismiss()
                            store.openInSafari()
                        }
                    }
                    if onPage && sync {
                        SheetRow(t("menu_send_to_device"), icon: "desktop") {
                            dismiss()
                            onSendToDevice()
                        }
                    }
                }
                .padding(.top, 12)
            }
        }
    }

    /// The eight actions on the page, four to a line; the grid runs 4 pt past the sheet's padding on both sides
    /// (the design's `margin: 0 -4px`).
    private func tileGrid(tab: MobileTab?, address: String, onPage: Bool, blocking: Bool) -> some View {
        let bookmarked = onPage && store.library.isBookmarked(address: address)
        let reading = onPage && store.library.isInReadingList(address: address)
        let desktop = onPage && store.library.usesDesktopSite(address: address)
        let shieldsOn = store.shields.enabled()
        let loading = tab?.loading == true
        let tiles = [
            MenuTile(icon: "share", label: t("common_share"), enabled: onPage) { show(.share) },
            MenuTile(
                icon: bookmarked ? "bm-on" : "bm", label: t(bookmarked ? "menu_edit_bookmark" : "menu_add_bookmark"),
                on: bookmarked, enabled: onPage, toggle: true
            ) {
                dismiss()
                onBookmark()
            },
            MenuTile(icon: "book", label: t("menu_reading_list"), on: reading, enabled: onPage, toggle: true) {
                dismiss()
                store.addToReadingList()
            },
            MenuTile(icon: "find", label: t("menu_find"), enabled: onPage) {
                dismiss()
                store.openFind()
            },
            MenuTile(icon: "desktop", label: t("menu_desktop_site"), on: desktop, enabled: onPage, toggle: true) {
                dismiss()
                store.toggleDesktopSite()
            },
            // Blocking is flipped in place: the sheet stays, and the page reloads behind it.
            MenuTile(
                icon: blocking ? "shield" : "shield-off", label: t("sheets_menu_block_site"),
                on: blocking, enabled: onPage && shieldsOn, toggle: true
            ) { store.setSiteBlocking(address, blocks: !blocking) },
            MenuTile(icon: "fwd", label: t("browser_forward"), enabled: tab?.canGoForward == true) {
                dismiss()
                store.goForward()
            },
            MenuTile(
                icon: loading ? "x" : "reload", label: t(loading ? "browser_stop" : "browser_reload"), enabled: onPage
            ) {
                dismiss()
                store.reloadOrStop()
            },
        ]
        return VStack(spacing: 4) {
            ForEach([0, 4], id: \.self) { first in
                HStack(spacing: 4) {
                    ForEach(first ..< first + 4, id: \.self) { index in
                        let tile = tiles[index]
                        SheetTile(icon: tile.icon, label: tile.label, on: tile.on, enabled: tile.enabled, toggle: tile.toggle, action: tile.action)
                    }
                }
            }
        }
        .padding(.horizontal, -4)
    }

    private func textSizeRow(address: String, onPage: Bool) -> some View {
        SheetRow(t("menu_text_size"), icon: "text", enabled: onPage, minHeight: 58, action: {
            dismiss()
            onTextSize()
        }) {
            HStack(spacing: 14) {
                SheetText(t("menu_percent", Int(store.library.textSize(address: address))), size: 15.5, color: sid.muted, tabular: true)
                SheetChevron()
            }
        }
    }

    @ViewBuilder
    private var tabAndLibraryRows: some View {
        SheetRow(t("common_new_tab"), icon: "plus") {
            dismiss()
            store.openTab("", inPrivate: false)
        }
        SheetRow(t("common_new_private_tab"), icon: "mask") {
            dismiss()
            store.openTab("", inPrivate: true)
        }
        SheetRow(t("menu_bookmarks"), icon: "bm", action: { open(.bookmarks) }) { SheetChevron() }
        SheetRow(t("menu_history"), icon: "clock", action: { open(.history) }) { SheetChevron() }
        SheetRow(t("menu_reading_list"), icon: "book", action: { open(.readingList) }) { SheetChevron() }
        SheetRow(t("menu_downloads"), icon: "download", action: { open(.downloads) }) { SheetChevron() }
        SheetRow(t("menu_settings"), icon: "sliders", action: { open(.settings) }) { SheetChevron() }
    }

    /// Shows a screen of the library over the page while the menu slides away.
    private func open(_ overlay: Overlay) {
        store.overlay = overlay
        dismiss()
    }
}

/// A choice of text size for the site in front, drawn as a sheet with the design's stepper (`A-  100%  A+`). Each press
/// moves one step of the list the bridge gives and applies it at once.
struct TextSizeSheet: View {
    let onDismiss: () -> Void

    init(onDismiss: @escaping () -> Void) { self.onDismiss = onDismiss }

    var body: some View {
        SidSheet(onDismiss: onDismiss, label: t("menu_text_size")) { TextSizeBody() }
    }
}

private struct TextSizeBody: View {
    @EnvironmentObject private var store: BrowserStore
    @Environment(\.sheetDismiss) private var dismiss

    var body: some View {
        let current = store.library.textSize(address: store.state.active?.address ?? "")
        let steps = textSizes()
        let smaller = steps.last { $0 < current }
        let larger = steps.first { $0 > current }
        SheetList {
            SheetRow(t("menu_text_size"), icon: "text", minHeight: 58) {
                SheetStepper(
                    value: t("menu_percent", Int(current)), canLess: smaller != nil, canMore: larger != nil,
                    onLess: { if let smaller { store.setTextSize(smaller) } },
                    onMore: { if let larger { store.setTextSize(larger) } }
                )
            }
        }
        SheetButton(t("common_done"), kind: .primary) { dismiss() }
            .padding(.top, 16)
    }
}
