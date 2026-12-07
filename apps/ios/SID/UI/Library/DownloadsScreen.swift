import QuickLook
import SwiftUI

/// The files downloaded, newest first, with progress for the ones still coming. A finished one opens in a preview
/// that can also share or save it.
struct DownloadsScreen: View {
    @Environment(\.dismiss) private var dismiss
    @EnvironmentObject private var store: BrowserStore
    @State private var downloads: [MobileDownload] = []
    @State private var loaded = false
    @State private var confirmingClear = false
    @State private var previewURL: URL?
    @State private var message: String?

    private var hasRunning: Bool { downloads.contains { $0.state == .running } }
    private var finishedCount: Int { downloads.filter { $0.state != .running }.count }

    var body: some View {
        NavigationStack {
            List {
                ForEach(downloads, id: \.id) { download in
                    row(download)
                }
            }
            .listStyle(.plain)
            .overlay {
                if loaded && downloads.isEmpty {
                    LibraryEmpty(
                        title: t("library_downloads_empty_title"),
                        message: t("library_downloads_empty_message"),
                        systemImage: "arrow.down.circle"
                    )
                }
            }
            .navigationTitle(t("library_downloads_title"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItemGroup(placement: .topBarTrailing) {
                    Button {
                        confirmingClear = true
                    } label: {
                        Label(t("library_downloads_clear_finished"), systemImage: "trash")
                    }
                    .disabled(finishedCount == 0)
                    DoneButton { dismiss() }
                }
            }
            .task(id: store.downloadsVersion) { reload() }
            // A running download moves on without the list being told each time: look again every second.
            .task(id: hasRunning) {
                while hasRunning && !Task.isCancelled {
                    try? await Task.sleep(for: .seconds(1))
                    if Task.isCancelled { break }
                    reload()
                }
            }
            .quickLookPreview($previewURL)
            .confirmationDialog(t("library_downloads_clear_title"), isPresented: $confirmingClear, titleVisibility: .visible) {
                Button(t("library_downloads_clear_finished"), role: .destructive) {
                    store.clearFinishedDownloads()
                    reload()
                }
                Button(t("common_cancel"), role: .cancel) {}
            } message: {
                Text(tplural("library_downloads_clear_message", finishedCount))
            }
        }
        .libraryMessage($message)
    }

    private func row(_ download: MobileDownload) -> some View {
        DownloadRow(
            download: download,
            onOpen: { open(download) },
            onCancel: { cancel(download) }
        )
        .swipeActions(edge: .trailing, allowsFullSwipe: true) {
            if download.state == .running {
                Button(role: .destructive) {
                    cancel(download)
                } label: {
                    Label(t("library_download_cancel"), systemImage: "xmark.circle")
                }
            } else {
                Button(role: .destructive) {
                    delete(download)
                } label: {
                    Label(t("common_delete"), systemImage: "trash")
                }
            }
        }
        .contextMenu {
            if download.state == .done {
                Button {
                    open(download)
                } label: {
                    Label(t("common_open"), systemImage: "doc.text.magnifyingglass")
                }
                Button {
                    share(download)
                } label: {
                    Label(t("common_share"), systemImage: "square.and.arrow.up")
                }
            }
            if download.state == .running {
                Button {
                    cancel(download)
                } label: {
                    Label(t("library_download_cancel"), systemImage: "xmark.circle")
                }
            } else {
                Button(role: .destructive) {
                    delete(download)
                } label: {
                    Label(t("common_delete"), systemImage: "trash")
                }
            }
        }
    }

    // MARK: Changes

    private func reload() {
        downloads = store.downloadList.list()
        loaded = true
    }

    private func fileURL(_ download: MobileDownload) -> URL? {
        let url = store.downloadFileURL(download)
        return FileManager.default.fileExists(atPath: url.path) ? url : nil
    }

    private func open(_ download: MobileDownload) {
        guard let url = fileURL(download) else {
            message = t("browser_download_missing")
            return
        }
        previewURL = url
    }

    private func share(_ download: MobileDownload) {
        guard let url = fileURL(download) else {
            message = t("browser_download_missing")
            return
        }
        store.presentShare([url])
    }

    private func cancel(_ download: MobileDownload) {
        store.cancelDownload(download.id)
        reload()
    }

    private func delete(_ download: MobileDownload) {
        store.removeDownload(download)
        reload()
        message = t("library_download_deleted", download.fileName)
    }
}
