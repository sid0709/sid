import SwiftUI

/// One folder of the bookmark tree (the top when `folder` is empty): its folders and pages, or, while words are
/// typed in the search field, every bookmark that has them.
struct BookmarkFolderView: View {
    let folder: [UInt32]
    var fallbackTitle = ""
    let nav: BookmarkNav

    @EnvironmentObject private var store: BrowserStore
    @State private var entries: [MobileBookmarkEntry] = []
    @State private var results: [MobileBookmark] = []
    /// The words `results` answer, so that "no matches" is not said before the search ran.
    @State private var resultsFor = ""
    @State private var loaded = false
    @State private var folderName: String?

    @State private var askingNewFolder = false
    @State private var newFolderName = ""
    @State private var renaming: MobileBookmarkEntry?
    @State private var renameText = ""
    @State private var deleting: MobileBookmarkEntry?
    @State private var editing: BookmarkEditTarget?

    private struct LoadKey: Hashable {
        let version: Int
        let query: String
    }

    private var query: String {
        nav.query.wrappedValue.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    private var searching: Bool { !query.isEmpty }

    var body: some View {
        List {
            if searching {
                ForEach(results, id: \.rowKey) { bookmark in
                    resultRow(bookmark)
                }
            } else {
                ForEach(entries, id: \.rowKey) { entry in
                    if entry.isFolder {
                        folderRow(entry)
                    } else {
                        pageRow(entry)
                    }
                }
            }
        }
        .listStyle(.plain)
        .overlay {
            BookmarkEmptyState(
                searching: searching,
                noResults: results.isEmpty && resultsFor == query,
                emptyList: loaded && entries.isEmpty,
                isTop: folder.isEmpty
            )
        }
        .navigationTitle(folder.isEmpty ? t("library_bookmarks_title") : (folderName ?? fallbackTitle))
        .navigationBarTitleDisplayMode(.inline)
        .searchable(text: nav.query, prompt: t("library_bookmarks_search"))
        .textInputAutocapitalization(.never)
        .autocorrectionDisabled()
        .toolbar {
            BookmarkToolbar(nav: nav, library: store.library) {
                newFolderName = ""
                askingNewFolder = true
            }
        }
        .task(id: LoadKey(version: store.libraryVersion, query: query)) { reload() }
        // Each kind of presentation sits on a view of its own, so that none shadows another.
        .alert(t("library_new_folder"), isPresented: $askingNewFolder) {
            TextField(t("library_folder_name"), text: $newFolderName)
            Button(t("library_create")) { createFolder() }
            Button(t("common_cancel"), role: .cancel) {}
        }
        .background {
            Color.clear.alert(t("library_folder_rename_title"), isPresented: renamingBinding, presenting: renaming) { entry in
                TextField(t("library_folder_name"), text: $renameText)
                Button(t("common_save")) { renameFolder(entry) }
                Button(t("common_cancel"), role: .cancel) {}
            }
        }
        .background {
            Color.clear.alert(t("library_folder_delete_title"), isPresented: deletingBinding, presenting: deleting) { entry in
                Button(t("common_delete"), role: .destructive) { deleteFolder(entry) }
                Button(t("common_cancel"), role: .cancel) {}
            } message: { entry in
                Text(deleteMessage(entry))
            }
        }
        .background {
            Color.clear.sheet(item: $editing) { target in
                AddBookmarkSheet(title: target.title, address: target.address)
            }
        }
    }

    // MARK: Rows

    private func folderRow(_ entry: MobileBookmarkEntry) -> some View {
        BookmarkFolderRow(entry: entry)
            .swipeActions(edge: .trailing, allowsFullSwipe: false) {
                Button(role: .destructive) {
                    deleting = entry
                } label: {
                    Label(t("common_delete"), systemImage: "trash")
                }
                Button {
                    startRename(entry)
                } label: {
                    Label(t("common_rename"), systemImage: "pencil")
                }
                .tint(.blue)
            }
            .contextMenu {
                Button {
                    startRename(entry)
                } label: {
                    Label(t("common_rename"), systemImage: "pencil")
                }
                Button(role: .destructive) {
                    deleting = entry
                } label: {
                    Label(t("common_delete"), systemImage: "trash")
                }
            }
    }

    private func pageRow(_ entry: MobileBookmarkEntry) -> some View {
        let place = MobilePlace(folder: entry.path, index: entry.index)
        return BookmarkPageRow(
            title: entry.title,
            address: entry.address,
            detail: hostOrAddress(entry.address),
            onOpen: { nav.onOpen(entry.address) }
        )
        .swipeActions(edge: .trailing, allowsFullSwipe: true) {
            removeButton(place)
            editButton(title: entry.title, address: entry.address)
        }
        .contextMenu {
            pageMenu(title: entry.title, address: entry.address, place: place)
        }
    }

    private func resultRow(_ bookmark: MobileBookmark) -> some View {
        BookmarkPageRow(
            title: bookmark.title,
            address: bookmark.address,
            detail: bookmarkResultDetail(bookmark),
            onOpen: { nav.onOpen(bookmark.address) }
        )
        .swipeActions(edge: .trailing, allowsFullSwipe: true) {
            removeButton(bookmark.place)
            editButton(title: bookmark.title, address: bookmark.address)
        }
        .contextMenu {
            pageMenu(title: bookmark.title, address: bookmark.address, place: bookmark.place)
        }
    }

    private func removeButton(_ place: MobilePlace) -> some View {
        Button(role: .destructive) {
            remove(place)
        } label: {
            Label(t("common_delete"), systemImage: "trash")
        }
    }

    private func editButton(title: String, address: String) -> some View {
        Button {
            editing = BookmarkEditTarget(title: title, address: address)
        } label: {
            Label(t("common_edit"), systemImage: "pencil")
        }
        .tint(.blue)
    }

    @ViewBuilder
    private func pageMenu(title: String, address: String, place: MobilePlace) -> some View {
        PageMenuItems(address: address, message: nav.message)
        Divider()
        Button {
            editing = BookmarkEditTarget(title: title, address: address)
        } label: {
            Label(t("common_edit"), systemImage: "pencil")
        }
        Button(role: .destructive) {
            remove(place)
        } label: {
            Label(t("common_delete"), systemImage: "trash")
        }
    }

    // MARK: Changes

    private func reload() {
        let library = store.library
        entries = library.bookmarkEntries(folder: folder)
        folderName = folder.isEmpty ? nil : library.bookmarkFolderName(folder: folder)
        results = searching ? library.searchBookmarks(query: query) : []
        resultsFor = query
        loaded = true
        // A folder that went away (another screen changed the tree) sends the list back up.
        if !folder.isEmpty && folderName == nil { nav.pop() }
    }

    private func remove(_ place: MobilePlace) {
        if store.library.removeBookmark(place: place) { store.libraryChanged() }
    }

    private func createFolder() {
        if store.library.addBookmarkFolder(parent: folder, title: newFolderName.trimmingCharacters(in: .whitespacesAndNewlines)) {
            store.libraryChanged()
        } else {
            nav.message.wrappedValue = t("library_folder_failed")
        }
    }

    private func startRename(_ entry: MobileBookmarkEntry) {
        renameText = entry.title
        renaming = entry
    }

    private func renameFolder(_ entry: MobileBookmarkEntry) {
        renaming = nil
        let name = renameText.trimmingCharacters(in: .whitespacesAndNewlines)
        if store.library.renameBookmarkFolder(folder: entry.path, title: name) {
            store.libraryChanged()
        } else {
            nav.message.wrappedValue = t("library_folder_failed")
        }
    }

    private func deleteFolder(_ entry: MobileBookmarkEntry) {
        deleting = nil
        if store.library.removeBookmarkFolder(folder: entry.path) { store.libraryChanged() }
    }

    private func deleteMessage(_ entry: MobileBookmarkEntry) -> String {
        entry.pageCount == 0
            ? t("library_folder_delete_empty", entry.title)
            : tplural("library_folder_delete_message", entry.title, Int(entry.pageCount))
    }

    private var renamingBinding: Binding<Bool> {
        Binding(get: { renaming != nil }, set: { if !$0 { renaming = nil } })
    }

    private var deletingBinding: Binding<Bool> {
        Binding(get: { deleting != nil }, set: { if !$0 { deleting = nil } })
    }
}
