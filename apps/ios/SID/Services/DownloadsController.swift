import UIKit
import WebKit

/// Files the person downloads: `WKDownload`s from pages and images from the long-press menu. The list (names,
/// sizes, how each ended) is the bridge's `MobileDownloads`; the files are in `Documents/Downloads`, which the
/// Files app shows under "On My iPhone > Sid".
@MainActor
final class DownloadsController: NSObject {
    private let list: MobileDownloads
    private unowned let store: BrowserStore
    let folder: URL

    private struct Running {
        let id: String
        let file: URL
        var observers: [NSKeyValueObservation]
    }

    private var running: [ObjectIdentifier: Running] = [:]
    private var downloads: [String: WKDownload] = [:]
    private var cancelled: Set<String> = []
    private var lastRefresh = Date.distantPast

    init(list: MobileDownloads, store: BrowserStore) {
        self.list = list
        self.store = store
        let documents = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0]
        folder = documents.appendingPathComponent("Downloads", isDirectory: true)
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        super.init()
    }

    // MARK: What the screens use

    func fileURL(_ item: MobileDownload) -> URL {
        folder.appendingPathComponent(item.fileName)
    }

    func cancel(_ id: String) {
        cancelled.insert(id)
        if let download = downloads[id] {
            download.cancel(nil)
        } else {
            list.finish(id: id, state: .cancelled)
            store.downloadsChanged()
        }
    }

    func remove(_ item: MobileDownload) {
        if item.state == .running { cancel(item.id) }
        try? FileManager.default.removeItem(at: fileURL(item))
        _ = list.remove(id: item.id)
        store.downloadsChanged()
    }

    func clearFinished() {
        for item in list.list() where item.state != .running {
            try? FileManager.default.removeItem(at: fileURL(item))
        }
        list.clearFinished()
        store.downloadsChanged()
    }

    private func takenNames() -> [String] {
        (try? FileManager.default.contentsOfDirectory(atPath: folder.path)) ?? []
    }

    // MARK: Images

    /// Saves the image at an address to the downloads folder.
    func downloadImage(_ address: String) {
        guard let url = URL(string: address), isWebPage(address: address) else { return }
        Task {
            do {
                let (temporary, response) = try await URLSession.shared.download(from: url)
                let suggested = response.suggestedFilename ?? url.lastPathComponent
                let name = uniqueFileName(suggested: suggested.isEmpty ? "image" : suggested, taken: takenNames())
                let id = list.start(fileName: name, address: address)
                do {
                    try FileManager.default.moveItem(at: temporary, to: folder.appendingPathComponent(name))
                    list.finish(id: id, state: .done)
                    store.toast(t("ios_download_saved", name))
                } catch {
                    list.finish(id: id, state: .failed)
                    store.toast(t("ios_download_image_failed"))
                }
                store.downloadsChanged()
            } catch {
                store.toast(t("ios_download_image_failed"))
            }
        }
    }

    // MARK: Following a download

    private func watch(_ download: WKDownload, id: String, file: URL) {
        downloads[id] = download
        let progress = download.progress
        let update: @Sendable (Progress, NSKeyValueObservedChange<Int64>) -> Void = { [weak self] _, _ in
            Task { @MainActor [weak self] in self?.report(id: id, progress: progress) }
        }
        running[ObjectIdentifier(download)] = Running(
            id: id, file: file,
            observers: [
                progress.observe(\.completedUnitCount, options: [.new], changeHandler: update),
                progress.observe(\.totalUnitCount, options: [.new], changeHandler: update),
            ]
        )
    }

    private func report(id: String, progress: Progress) {
        let total = progress.totalUnitCount > 0 ? UInt64(progress.totalUnitCount) : nil
        list.progress(id: id, bytes: UInt64(max(progress.completedUnitCount, 0)), total: total)
        // The list on screen moves about three times a second, not at every chunk.
        if Date().timeIntervalSince(lastRefresh) > 0.3 {
            lastRefresh = Date()
            store.downloadsChanged()
        }
    }

    private func end(_ download: WKDownload, state: MobileDownloadState) {
        guard let entry = running.removeValue(forKey: ObjectIdentifier(download)) else { return }
        entry.observers.forEach { $0.invalidate() }
        downloads.removeValue(forKey: entry.id)
        let wasCancelled = cancelled.remove(entry.id) != nil
        let result: MobileDownloadState = wasCancelled && state == .failed ? .cancelled : state
        list.finish(id: entry.id, state: result)
        if result != .done { try? FileManager.default.removeItem(at: entry.file) }
        if result == .done { store.toast(t("ios_download_saved", entry.file.lastPathComponent)) }
        store.downloadsChanged()
    }
}

extension DownloadsController: WKDownloadDelegate {
    func download(
        _ download: WKDownload, decideDestinationUsing response: URLResponse, suggestedFilename: String,
        completionHandler: @escaping @MainActor (URL?) -> Void
    ) {
        let name = uniqueFileName(suggested: suggestedFilename, taken: takenNames())
        let address = response.url?.absoluteString ?? download.originalRequest?.url?.absoluteString ?? ""
        let begin: () -> Void = { [self] in
            let id = list.start(fileName: name, address: address)
            watch(download, id: id, file: folder.appendingPathComponent(name))
            store.downloadsChanged()
            store.toast(t("browser_download_started", name))
            completionHandler(folder.appendingPathComponent(name))
        }
        if let warning = downloadWarning(fileName: name, address: address) {
            let host = displayHost(address: address)
            store.ask(PendingDownload(
                fileName: name, host: host.isEmpty ? address : host, warning: warning,
                confirm: begin, cancel: { completionHandler(nil) }
            ))
        } else {
            begin()
        }
    }

    func download(
        _ download: WKDownload, willPerformHTTPRedirection response: HTTPURLResponse, newRequest request: URLRequest,
        decisionHandler: @escaping @MainActor (WKDownload.RedirectPolicy) -> Void
    ) {
        decisionHandler(.allow)
    }

    func downloadDidFinish(_ download: WKDownload) {
        end(download, state: .done)
    }

    func download(_ download: WKDownload, didFailWithError error: Error, resumeData: Data?) {
        end(download, state: .failed)
    }
}
