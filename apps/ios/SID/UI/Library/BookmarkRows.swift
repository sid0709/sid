import SwiftUI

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

/// "Bookmarks > Work > Notes" as chips: each one above the last jumps up to that folder. `names` are the folders from
/// the top; `onNavigate` is given how many of them to stay in (none for the top).
struct BookmarkBreadcrumb: View {
    let names: [String]
    let onNavigate: (Int) -> Void

    var body: some View {
        ScrollView(.horizontal) {
            HStack(spacing: 8) {
                Crumb(label: t("library_bookmarks_title"), last: false) { onNavigate(0) }
                ForEach(names.indices, id: \.self) { index in
                    Crumb(label: names[index], last: index == names.count - 1) { onNavigate(index + 1) }
                }
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 6)
        }
        .scrollIndicators(.hidden)
    }
}

/// One chip of the breadcrumb (the design's `.chip`); the last one is where the list is and does nothing.
private struct Crumb: View {
    @Environment(\.sid) private var sid
    let label: String
    let last: Bool
    let action: () -> Void

    var body: some View {
        if last {
            face
                .background(sid.wash, in: Capsule())
                .accessibilityAddTraits(.isSelected)
        } else {
            Button(action: action) { face }
                .buttonStyle(LibraryPressStyle(rest: sid.wash, held: sid.pill, shape: Capsule()))
        }
    }

    private var face: some View {
        HStack(spacing: 7) {
            LibText(label, size: 13.5, color: last ? sid.accent : sid.ink, weight: 620)
            if !last { SidIcon("chev", size: 17, tint: sid.muted) }
        }
        .padding(.horizontal, 14)
        .frame(height: 38)
    }
}

/// The row at the top of a folder that goes up to the folder around it: `label` is that folder's name.
struct BookmarkBackRow: View {
    let label: String
    let action: () -> Void

    var body: some View {
        LibraryRow(onClick: action, lead: { LibraryRowTile(icon: "back") }) {
            LibraryRowTitle(label)
        }
    }
}

/// A folder in a list: its name and how many bookmarks it holds, a menu to rename or delete it, and a chevron.
struct BookmarkFolderRow: View {
    @Environment(\.sid) private var sid
    let entry: MobileBookmarkEntry
    let onOpen: () -> Void
    let onRename: () -> Void
    let onDelete: () -> Void

    var body: some View {
        LibraryRow(
            onClick: onOpen,
            lead: { LibraryRowTile(icon: "folder") },
            trailing: {
                LibraryRowMenu(label: t("library_options_for", entry.title)) { close in
                    LibraryPopItem(icon: "text", label: t("common_rename")) {
                        close()
                        onRename()
                    }
                    LibraryPopItem(icon: "trash", label: t("common_delete"), danger: true) {
                        close()
                        onDelete()
                    }
                }
                SidIcon("chev", tint: sid.ink)
            }
        ) {
            LibraryRowTitle(entry.title)
            LibraryRowSub(tplural("library_folder_pages", Int(entry.pageCount)))
        }
    }
}

/// A bookmarked page in a list: thrown away by pulling it to the left. `detail` is the host in a folder and "folder ·
/// host" in search results.
struct BookmarkPageRow: View {
    let identity: AnyHashable
    let title: String
    let address: String
    let detail: String
    let onOpen: () -> Void
    let onEdit: () -> Void
    let onDelete: () -> Void
    let onMessage: (String) -> Void

    var body: some View {
        let shown = title.isEmpty ? address : title
        LibrarySwipeRow(identity: identity, onThrown: onDelete) {
            LibraryRow(
                onClick: onOpen,
                endPadding: 6,
                lead: { SiteFav(host: hostOrAddress(address)) },
                trailing: {
                    LibraryRowMenu(label: t("library_options_for", shown)) { close in
                        PageMenuItems(address: address, close: close, onMessage: onMessage)
                        LibraryPopDivider()
                        BookmarkEditItems(close: close, onEdit: onEdit, onDelete: onDelete)
                    }
                }
            ) {
                LibraryRowTitle(shown)
                LibraryRowSub(detail)
            }
        }
    }
}

/// Edit and delete, the two menu lines only a bookmark has.
struct BookmarkEditItems: View {
    let close: () -> Void
    let onEdit: () -> Void
    let onDelete: () -> Void

    var body: some View {
        LibraryPopItem(icon: "bm-on", label: t("common_edit")) {
            close()
            onEdit()
        }
        LibraryPopItem(icon: "trash", label: t("common_delete"), danger: true) {
            close()
            onDelete()
        }
    }
}

/// The detail line of a search result: its folder and its host.
func bookmarkResultDetail(_ bookmark: MobileBookmark) -> String {
    let host = hostOrAddress(bookmark.address)
    guard let folder = bookmark.folder else { return host }
    return t("library_result_detail", folder, host)
}
