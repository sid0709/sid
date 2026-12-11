import SwiftUI

/// Pages saved to read later, newest first. A page is taken off the list by pulling its row to the left, as in the
/// design. `onOpen` gets the address of the page that was chosen; the presenter closes the screen.
struct ReadingListScreen: View {
    let onOpen: (String) -> Void

    @EnvironmentObject private var store: BrowserStore
    @StateObject private var overlays = LibraryOverlays()
    @State private var sites: [MobileSite] = []
    @State private var loaded = false

    var body: some View {
        LibraryPage(section: .readingList, title: t("library_reading_title"), overlays: overlays) {
            LibraryHeaderButton(icon: "trash", label: t("library_reading_clear"), enabled: !sites.isEmpty, action: askClear)
        } content: {
            content
        }
        .task(id: store.libraryVersion) {
            sites = store.library.readingList()
            loaded = true
        }
    }

    @ViewBuilder
    private var content: some View {
        if loaded && sites.isEmpty {
            LibraryEmpty(
                icon: "book", title: t("library_reading_empty_title"), message: t("library_reading_empty_message")
            )
        } else {
            LibraryList {
                ForEach(sites, id: \.address) { site in
                    ReadingRow(site: site, onOpen: { onOpen(site.address) }, onRemove: { remove(site) }, onMessage: overlays.showToast)
                }
            }
        }
    }

    private func askClear() {
        overlays.confirm(
            title: t("library_reading_clear_title"), message: t("library_reading_clear_message"), ok: t("library_reading_clear")
        ) {
            store.library.clearReadingList()
            store.libraryChanged()
        }
    }

    private func remove(_ site: MobileSite) {
        if store.library.removeFromReadingList(address: site.address) {
            store.libraryChanged()
            overlays.showToast(t("library_reading_removed"))
        }
    }
}

private struct ReadingRow: View {
    let site: MobileSite
    let onOpen: () -> Void
    let onRemove: () -> Void
    let onMessage: (String) -> Void

    var body: some View {
        let title = site.title.isEmpty ? site.address : site.title
        let host = hostOrAddress(site.address)
        LibrarySwipeRow(identity: site, onThrown: onRemove) {
            LibraryRow(
                onClick: onOpen,
                endPadding: 6,
                lead: { SiteFav(host: host) },
                trailing: {
                    LibraryRowMenu(label: t("library_options_for", title)) { close in
                        PageMenuItems(address: site.address, close: close, onMessage: onMessage)
                        LibraryPopDivider()
                        LibraryPopItem(icon: "trash", label: t("common_remove"), danger: true) {
                            close()
                            onRemove()
                        }
                    }
                }
            ) {
                LibraryRowTitle(title, lines: 2)
                LibraryRowSub(host)
            }
        }
    }
}
