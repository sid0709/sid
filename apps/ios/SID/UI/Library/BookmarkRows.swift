import SwiftUI

/// A folder of the bookmark tree as a stop in the navigation stack: its path (empty for the top) and the name it
/// had when it was chosen, which the screen shows until it has read the name again.
struct BookmarkFolder: Hashable {
    let path: [UInt32]
    var title = ""
}

/// What the folder screens share: the words typed in the search field, the message line, how to go up a folder,
/// how to close the whole screen and what to do with a page that was chosen.
struct BookmarkNav {
    let query: Binding<String>
    let message: Binding<String?>
    let pop: () -> Void
    let close: () -> Void
    let onOpen: (String) -> Void
    let transfer: BookmarkTransfer
}

/// A bookmark that is being edited. The sheet looks it up by its address.
struct BookmarkEditTarget: Identifiable {
    let id = UUID()
    let title: String
    let address: String
}

extension MobileBookmarkEntry {
    /// A key for a list row that stays the same while the row stays where it is.
    var rowKey: String {
        let location = path.map(String.init).joined(separator: "/")
        return isFolder ? "f\(location)" : "p\(location):\(index)"
    }
}

extension MobileBookmark {
    var rowKey: String {
        "s\(place.folder.map(String.init).joined(separator: "/")):\(place.index)"
    }
}

/// A folder in a list: its name and how many bookmarks it holds, with a chevron.
struct BookmarkFolderRow: View {
    let entry: MobileBookmarkEntry

    var body: some View {
        NavigationLink(value: BookmarkFolder(path: entry.path, title: entry.title)) {
            HStack(spacing: 12) {
                Image(systemName: "folder")
                    .font(.title3)
                    .foregroundStyle(Color.accentColor)
                    .frame(minWidth: 28)
                    .accessibilityHidden(true)
                VStack(alignment: .leading, spacing: 2) {
                    Text(entry.title)
                        .font(.body)
                        .lineLimit(1)
                        .truncationMode(.tail)
                    Text(tplural("library_folder_pages", Int(entry.pageCount)))
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                        .lineLimit(1)
                }
            }
            .accessibilityElement(children: .combine)
        }
    }
}

/// A bookmarked page in a list.
struct BookmarkPageRow: View {
    let title: String
    let address: String
    /// "folder · host" in search results, the host in a folder.
    let detail: String
    let onOpen: () -> Void

    var body: some View {
        Button(action: onOpen) {
            PageRowLabel(title: title, address: address, detail: detail)
        }
        .buttonStyle(.plain)
    }
}

/// The detail line of a search result: its folder and its host.
func bookmarkResultDetail(_ bookmark: MobileBookmark) -> String {
    let host = hostOrAddress(bookmark.address)
    guard let folder = bookmark.folder else { return host }
    return t("library_result_detail", folder, host)
}

/// What a bookmarks list says when it has nothing to show.
struct BookmarkEmptyState: View {
    let searching: Bool
    let noResults: Bool
    let emptyList: Bool
    let isTop: Bool

    var body: some View {
        if searching {
            if noResults {
                LibraryEmpty(title: t("library_search_no_results"), systemImage: "magnifyingglass")
            }
        } else if emptyList {
            if isTop {
                LibraryEmpty(
                    title: t("library_bookmarks_empty_title"),
                    message: t("library_bookmarks_empty_message"),
                    systemImage: "star"
                )
            } else {
                LibraryEmpty(
                    title: t("library_folder_empty_title"),
                    message: t("library_folder_empty_message"),
                    systemImage: "folder"
                )
            }
        }
    }
}

/// The top bar of a bookmarks list: a new folder, import and export, and Done.
struct BookmarkToolbar: ToolbarContent {
    let nav: BookmarkNav
    let library: MobileLibrary
    let onNewFolder: () -> Void

    var body: some ToolbarContent {
        ToolbarItemGroup(placement: .topBarTrailing) {
            Button(action: onNewFolder) {
                Label(t("library_new_folder"), systemImage: "folder.badge.plus")
            }
            Menu {
                Button {
                    nav.transfer.importing = true
                } label: {
                    Label(t("library_import_bookmarks"), systemImage: "square.and.arrow.down")
                }
                Button {
                    nav.transfer.startExport(library)
                } label: {
                    Label(t("library_export_bookmarks"), systemImage: "square.and.arrow.up")
                }
            } label: {
                Label(t("common_more_options"), systemImage: "ellipsis.circle")
            }
            DoneButton(action: nav.close)
        }
    }
}
