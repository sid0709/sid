import SwiftUI

// Pieces the library pages (bookmarks, history, reading list, downloads) share.

/// The popover lines every page row shares: open in a new tab, in a private tab, copy the link, share it. `close`
/// closes the popover; `onMessage` says what happened in the page's toast.
struct PageMenuItems: View {
    @EnvironmentObject private var store: BrowserStore
    let address: String
    let close: () -> Void
    let onMessage: (String) -> Void

    var body: some View {
        LibraryPopItem(icon: "plus", label: t("common_open_in_new_tab")) {
            close()
            store.openTab(address, inPrivate: false, background: true)
            onMessage(t("browser_opened_new_tab"))
        }
        LibraryPopItem(icon: "mask", label: t("common_open_in_private_tab")) {
            close()
            store.openTab(address, inPrivate: true, background: true)
            onMessage(t("browser_opened_private_tab"))
        }
        LibraryPopItem(icon: "copy", label: t("common_copy_link")) {
            close()
            store.copyLink(address)
            onMessage(t("library_link_copied"))
        }
        LibraryPopItem(icon: "share", label: t("common_share")) {
            close()
            store.shareLink(address)
        }
    }
}

/// The host to show for an address, or the address itself when it has none.
func hostOrAddress(_ address: String) -> String {
    let host = displayHost(address: address)
    return host.isEmpty ? address : host
}
