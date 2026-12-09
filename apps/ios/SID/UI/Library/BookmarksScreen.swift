import SwiftUI
import UniformTypeIdentifiers

/// The bookmarks: folders to open and pages to tap, a search over all of them, new folders, and import and export of
/// a bookmarks HTML file. A page row is thrown away by pulling it to the left, as in the design. `onOpen` gets the
/// address of the page that was chosen; the presenter closes the screen.
struct BookmarksScreen: View {
    let onOpen: (String) -> Void

    @EnvironmentObject private var store: BrowserStore
    @StateObject private var overlays = LibraryOverlays()
    @StateObject private var transfer = BookmarkTransfer()
    /// The path of the folder that is open; empty for the top.
    @State private var path: [UInt32] = []
    @State private var query = ""
    @State private var entries: [MobileBookmarkEntry] = []
    @State private var results: [MobileBookmark] = []
    /// The words `results` answer, so that "no matches" is not said before the search ran.
    @State private var resultsFor = ""
    @State private var loaded = false
    /// The names of the folders from the top down to the open one.
    @State private var crumbs: [String] = []
    @State private var editing: BookmarkEditTarget?
    @State private var menuAnchor = LibraryAnchorBox()

    private struct LoadKey: Hashable {
        let version: Int
        let path: [UInt32]
        let words: String
    }

    private var words: String { query.trimmingCharacters(in: .whitespacesAndNewlines) }
    private var searching: Bool { !words.isEmpty }
    private var parentTitle: String { crumbs.dropLast().last ?? t("library_bookmarks_title") }

    var body: some View {
        LibraryPage(
            section: .bookmarks,
            title: crumbs.last ?? t("library_bookmarks_title"),
            overlays: overlays,
            search: LibrarySearch(text: $query, placeholder: t("library_bookmarks_search"))
        ) {
            LibraryHeaderButton(icon: "dots", label: t("common_more_options"), action: openMenu)
                .libraryAnchor(menuAnchor)
        } content: {
            content
        }
        .task(id: LoadKey(version: store.libraryVersion, path: path, words: words)) { reload() }
        .fileImporter(isPresented: $transfer.importing, allowedContentTypes: [.html]) { result in
            Task { await transfer.finishImport(result, store: store, showMessage: overlays.showToast) }
        }
        .background {
            // A node of its own: an importer and an exporter on one view can shadow each other.
            Color.clear.fileExporter(
                isPresented: $transfer.exporting,
                document: transfer.document,
                contentType: .html,
                defaultFilename: BookmarkTransfer.exportName
            ) { result in
                transfer.finishExport(result, showMessage: overlays.showToast)
            }
        }
        .overlay {
            // The sheet that edits a bookmark: it is drawn over the page and tells when it has slid away.
            if let target = editing {
                AddBookmarkSheet(title: target.title, address: target.address, onDismiss: { editing = nil })
                    .id(target.id)
            }
        }
    }

    // MARK: What the page shows

    @ViewBuilder
    private var content: some View {
        if !loaded {
            Color.clear
        } else if searching {
            searchResults
        } else {
            VStack(spacing: 0) {
                if path.count >= 2 {
                    BookmarkBreadcrumb(names: crumbs) { path = Array(path.prefix($0)) }
                }
                if entries.isEmpty {
                    emptyFolder
                } else {
                    entryList
                }
            }
        }
    }

    @ViewBuilder
    private var emptyFolder: some View {
        if path.isEmpty {
            LibraryEmpty(
                icon: "bm", title: t("library_bookmarks_empty_title"), message: t("library_bookmarks_empty_message")
            )
        } else {
            VStack(spacing: 0) {
                BookmarkBackRow(label: parentTitle, action: goUp)
                LibraryEmpty(
                    icon: "folder", title: t("library_folder_empty_title"), message: t("library_folder_empty_message")
                )
            }
        }
    }

    private var entryList: some View {
        LibraryList {
            if !path.isEmpty { BookmarkBackRow(label: parentTitle, action: goUp) }
            ForEach(entries, id: \.rowKey) { entry in
                if entry.isFolder {
                    BookmarkFolderRow(
                        entry: entry,
                        onOpen: { path = entry.path },
                        onRename: { rename(entry) },
                        onDelete: {
                            overlays.confirmDeleteFolder(name: entry.title, pageCount: Int(entry.pageCount)) {
                                if store.library.removeBookmarkFolder(folder: entry.path) { store.libraryChanged() }
                            }
                        }
                    )
                } else {
                    BookmarkPageRow(
                        identity: entry,
                        title: entry.title,
                        address: entry.address,
                        detail: hostOrAddress(entry.address),
                        onOpen: { onOpen(entry.address) },
                        onEdit: { editing = BookmarkEditTarget(title: entry.title, address: entry.address) },
                        onDelete: { remove(MobilePlace(folder: entry.path, index: entry.index)) },
                        onMessage: overlays.showToast
                    )
                }
            }
        }
    }

    /// The search results: every bookmark with the words, from any folder, with its folder as detail.
    @ViewBuilder
    private var searchResults: some View {
        if results.isEmpty {
            if resultsFor == words {
                LibraryEmpty(icon: "search", title: t("library_search_no_results"))
            }
        } else {
            LibraryList {
                ForEach(results, id: \.rowKey) { bookmark in
                    BookmarkPageRow(
                        identity: bookmark,
                        title: bookmark.title,
                        address: bookmark.address,
                        detail: bookmarkResultDetail(bookmark),
                        onOpen: { onOpen(bookmark.address) },
                        onEdit: { editing = BookmarkEditTarget(title: bookmark.title, address: bookmark.address) },
                        onDelete: { remove(bookmark.place) },
                        onMessage: overlays.showToast
                    )
                }
            }
        }
    }

    // MARK: The menu in the header

    private func openMenu() {
        overlays.showPopover(anchor: menuAnchor.frame) {
            LibraryPopItem(icon: "folder", label: t("library_new_folder")) {
                overlays.closePopover()
                newFolder()
            }
            LibraryPopItem(icon: "download", label: t("library_import_bookmarks")) {
                overlays.closePopover()
                transfer.importing = true
            }
            LibraryPopItem(icon: "share", label: t("library_export_bookmarks")) {
                overlays.closePopover()
                transfer.startExport(store.library)
            }
        }
    }

    // MARK: Loading and changes

    private func reload() {
        let library = store.library
        let names = path.indices.map { library.bookmarkFolderName(folder: Array(path.prefix($0 + 1))) }
        // A folder that went away (another screen changed the tree) sends the list back up.
        if let last = names.last, last == nil {
            path.removeLast()
            return
        }
        crumbs = names.map { $0 ?? "" }
        entries = library.bookmarkEntries(folder: path)
        results = searching ? library.searchBookmarks(query: words) : []
        resultsFor = words
        loaded = true
    }

    private func goUp() {
        if !path.isEmpty { path.removeLast() }
    }

    private func remove(_ place: MobilePlace) {
        if store.library.removeBookmark(place: place) { store.libraryChanged() }
    }

    private func newFolder() {
        let parent = path
        overlays.askFolderName(title: t("library_new_folder"), initial: "", confirmLabel: t("library_create")) { name in
            if store.library.addBookmarkFolder(parent: parent, title: name) {
                store.libraryChanged()
            } else {
                overlays.showToast(t("library_folder_failed"))
            }
        }
    }

    private func rename(_ entry: MobileBookmarkEntry) {
        overlays.askFolderName(
            title: t("library_folder_rename_title"), initial: entry.title, confirmLabel: t("common_save")
        ) { name in
            if store.library.renameBookmarkFolder(folder: entry.path, title: name) {
                store.libraryChanged()
            } else {
                overlays.showToast(t("library_folder_failed"))
            }
        }
    }
}
