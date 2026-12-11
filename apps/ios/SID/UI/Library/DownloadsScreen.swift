import QuickLook
import SwiftUI

/// The files downloaded, newest first, with progress for the ones still coming. A finished download opens in a preview
/// that can also share or save it.
struct DownloadsScreen: View {
    @EnvironmentObject private var store: BrowserStore
    @StateObject private var overlays = LibraryOverlays()
    @State private var downloads: [MobileDownload] = []
    @State private var loaded = false
    @State private var previewURL: URL?

    private var hasRunning: Bool { downloads.contains { $0.state == .running } }
    private var finishedCount: Int { downloads.filter { $0.state != .running }.count }

    var body: some View {
        LibraryPage(section: .downloads, title: t("library_downloads_title"), overlays: overlays) {
            LibraryHeaderButton(
                icon: "trash", label: t("library_downloads_clear_finished"), enabled: finishedCount > 0, action: askClear
            )
        } content: {
            content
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
    }

    @ViewBuilder
    private var content: some View {
        if loaded && downloads.isEmpty {
            LibraryEmpty(
                icon: "download", title: t("library_downloads_empty_title"), message: t("library_downloads_empty_message")
            )
        } else {
            LibraryList {
                ForEach(downloads, id: \.id) { download in
                    DownloadRow(
                        download: download,
                        onOpen: { open(download) },
                        onShare: { share(download) },
                        onCancel: { cancel(download) },
                        onDelete: { delete(download) }
                    )
                }
            }
        }
    }

    private func askClear() {
        overlays.confirm(
            title: t("library_downloads_clear_title"),
            message: tplural("library_downloads_clear_message", finishedCount),
            ok: t("library_downloads_clear_finished")
        ) {
            store.clearFinishedDownloads()
            reload()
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
            overlays.showToast(t("browser_download_missing"))
            return
        }
        previewURL = url
    }

    private func share(_ download: MobileDownload) {
        guard let url = fileURL(download) else {
            overlays.showToast(t("browser_download_missing"))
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
        overlays.showToast(t("library_download_deleted", download.fileName))
    }
}
