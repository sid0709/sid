import SwiftUI
import UniformTypeIdentifiers

/// A bookmarks file to save: the HTML every browser imports.
struct BookmarksDocument: FileDocument {
    static var readableContentTypes: [UTType] { [.html] }
    static var writableContentTypes: [UTType] { [.html] }

    var text: String

    init(text: String) {
        self.text = text
    }

    init(configuration: ReadConfiguration) throws {
        text = String(decoding: configuration.file.regularFileContents ?? Data(), as: UTF8.self)
    }

    func fileWrapper(configuration: WriteConfiguration) throws -> FileWrapper {
        FileWrapper(regularFileWithContents: Data(text.utf8))
    }
}

/// The two ways bookmarks leave and enter: a bookmarks HTML file the person picks or creates. The screen puts
/// `.fileImporter` and `.fileExporter` on the flags below and calls `finishImport` and `finishExport` with the result.
@MainActor
final class BookmarkTransfer: ObservableObject {
    @Published var importing = false
    @Published var exporting = false
    private(set) var document = BookmarksDocument(text: "")

    /// The biggest bookmarks file read: the bridge's own limit.
    nonisolated private static let largestFile = 32 * 1024 * 1024

    /// The name offered for the saved file, without the extension (the exporter adds it).
    static var exportName: String {
        (t("library_export_file_name") as NSString).deletingPathExtension
    }

    func startExport(_ library: MobileLibrary) {
        document = BookmarksDocument(text: library.exportBookmarksHtml())
        exporting = true
    }

    func finishExport(_ result: Result<URL, Error>, message: Binding<String?>) {
        switch result {
        case .success:
            message.wrappedValue = t("library_export_done")
        case .failure(let error):
            // Leaving the picker without saving is not a failure.
            if (error as? CocoaError)?.code != .userCancelled {
                message.wrappedValue = t("library_export_failed")
            }
        }
    }

    private enum Outcome {
        case unreadable
        case notBookmarks
        case done(found: Int, added: Int)
    }

    func finishImport(_ result: Result<URL, Error>, store: BrowserStore, message: Binding<String?>) async {
        guard case .success(let url) = result else {
            if case .failure(let error) = result, (error as? CocoaError)?.code != .userCancelled {
                message.wrappedValue = t("library_import_failed")
            }
            return
        }
        let library = store.library
        let fallbackSource = t("library_import_source")
        let outcome: Outcome = await Task.detached(priority: .userInitiated) {
            let access = url.startAccessingSecurityScopedResource()
            defer { if access { url.stopAccessingSecurityScopedResource() } }
            guard let html = Self.readLimited(url) else { return Outcome.unreadable }
            // A file that is no bookmarks file is told apart before the bridge reads it.
            guard html.range(of: "NETSCAPE-Bookmark-file", options: .caseInsensitive) != nil else {
                return Outcome.notBookmarks
            }
            let name = url.deletingPathExtension().lastPathComponent.trimmingCharacters(in: .whitespacesAndNewlines)
            let imported = library.importBookmarksHtml(html: html, source: name.isEmpty ? fallbackSource : name)
            return imported.found == 0
                ? Outcome.notBookmarks
                : Outcome.done(found: Int(imported.found), added: Int(imported.added))
        }.value
        switch outcome {
        case .unreadable:
            message.wrappedValue = t("library_import_failed")
        case .notBookmarks:
            message.wrappedValue = t("library_import_not_bookmarks")
        case .done(let found, let added):
            if added > 0 {
                store.libraryChanged()
                message.wrappedValue = tplural("library_import_done", added, found)
            } else {
                message.wrappedValue = tplural("library_import_nothing_new", found)
            }
        }
    }

    /// The file's text, or nil when it cannot be read or is bigger than the limit.
    nonisolated private static func readLimited(_ url: URL) -> String? {
        guard let handle = try? FileHandle(forReadingFrom: url) else { return nil }
        defer { try? handle.close() }
        guard let data = try? handle.read(upToCount: largestFile + 1), data.count <= largestFile else { return nil }
        return String(decoding: data, as: UTF8.self)
    }
}
