import SwiftUI
import UniformTypeIdentifiers

/// The bookmarks: folders to open and pages to tap, a search over all of them, new folders, and import and export of
/// a bookmarks HTML file. `onOpen` gets the address of the page that was chosen; the presenter closes the screen.
struct BookmarksScreen: View {
    let onOpen: (String) -> Void

    @Environment(\.dismiss) private var dismiss
    @EnvironmentObject private var store: BrowserStore
    @StateObject private var transfer = BookmarkTransfer()
    @State private var path: [BookmarkFolder] = []
    @State private var query = ""
    @State private var message: String?

    var body: some View {
        let nav = BookmarkNav(
            query: $query,
            message: $message,
            pop: { if !path.isEmpty { path.removeLast() } },
            close: { dismiss() },
            onOpen: onOpen,
            transfer: transfer
        )
        NavigationStack(path: $path) {
            BookmarkFolderView(folder: [], nav: nav)
                .navigationDestination(for: BookmarkFolder.self) { folder in
                    BookmarkFolderView(folder: folder.path, fallbackTitle: folder.title, nav: nav)
                }
        }
        .libraryMessage($message)
        .fileImporter(isPresented: $transfer.importing, allowedContentTypes: [.html]) { result in
            Task { await transfer.finishImport(result, store: store, message: $message) }
        }
        .background {
            // A node of its own: an importer and an exporter on one view can shadow each other.
            Color.clear.fileExporter(
                isPresented: $transfer.exporting,
                document: transfer.document,
                contentType: .html,
                defaultFilename: BookmarkTransfer.exportName
            ) { result in
                transfer.finishExport(result, message: $message)
            }
        }
    }
}
