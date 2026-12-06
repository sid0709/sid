import SwiftUI

/// Pages saved to read later, newest first. `onOpen` gets the address of the page that was chosen; the presenter
/// closes the screen.
struct ReadingListScreen: View {
    let onOpen: (String) -> Void

    @Environment(\.dismiss) private var dismiss
    @EnvironmentObject private var store: BrowserStore
    @State private var sites: [MobileSite] = []
    @State private var loaded = false
    @State private var confirmingClear = false
    @State private var message: String?

    var body: some View {
        NavigationStack {
            List {
                ForEach(sites, id: \.address) { site in
                    row(site)
                }
            }
            .listStyle(.plain)
            .overlay {
                if loaded && sites.isEmpty {
                    LibraryEmpty(
                        title: t("library_reading_empty_title"),
                        message: t("library_reading_empty_message"),
                        systemImage: "eyeglasses"
                    )
                }
            }
            .navigationTitle(t("library_reading_title"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItemGroup(placement: .topBarTrailing) {
                    Button {
                        confirmingClear = true
                    } label: {
                        Label(t("library_reading_clear"), systemImage: "trash")
                    }
                    .disabled(sites.isEmpty)
                    DoneButton { dismiss() }
                }
            }
            .task(id: store.libraryVersion) {
                sites = store.library.readingList()
                loaded = true
            }
            .confirmationDialog(t("library_reading_clear_title"), isPresented: $confirmingClear, titleVisibility: .visible) {
                Button(t("library_reading_clear"), role: .destructive) {
                    store.library.clearReadingList()
                    store.libraryChanged()
                }
                Button(t("common_cancel"), role: .cancel) {}
            } message: {
                Text(t("library_reading_clear_message"))
            }
        }
        .libraryMessage($message)
    }

    private func row(_ site: MobileSite) -> some View {
        Button {
            onOpen(site.address)
        } label: {
            PageRowLabel(
                title: site.title,
                address: site.address,
                detail: hostOrAddress(site.address),
                systemImage: "eyeglasses",
                titleLines: 2
            )
        }
        .buttonStyle(.plain)
        .swipeActions(edge: .trailing, allowsFullSwipe: true) {
            removeButton(site)
        }
        .contextMenu {
            PageMenuItems(address: site.address, message: $message)
            Divider()
            Button(role: .destructive) {
                remove(site)
            } label: {
                Label(t("common_remove"), systemImage: "trash")
            }
        }
    }

    private func removeButton(_ site: MobileSite) -> some View {
        Button(role: .destructive) {
            remove(site)
        } label: {
            Label(t("common_remove"), systemImage: "trash")
        }
    }

    private func remove(_ site: MobileSite) {
        if store.library.removeFromReadingList(address: site.address) {
            store.libraryChanged()
            message = t("library_reading_removed")
        }
    }
}
