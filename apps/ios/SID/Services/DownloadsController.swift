import Photos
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
            // WebKit may answer a cancel only here and not through the delegate; `end` is safe to run twice.
            download.cancel { [weak self] _ in
                Task { @MainActor [weak self] in self?.end(download, state: .failed) }
            }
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

    /// Fetches an image the way the page did: with the page's cookies and its address as the referrer, in a session that
    /// keeps nothing (a private tab's image leaves no cache or cookie behind).
    private func fetch(_ url: URL, page: PageController?) async throws -> (URL, URLResponse) {
        var request = URLRequest(url: url)
        if let page {
            if let referrer = page.webView.url?.absoluteString { request.setValue(referrer, forHTTPHeaderField: "Referer") }
            let cookies = await page.webView.configuration.websiteDataStore.httpCookieStore.allCookies()
            let matching = cookies.filter { cookie in
                guard let host = url.host?.lowercased() else { return false }
                let domain = cookie.domain.lowercased().trimmingCharacters(in: CharacterSet(charactersIn: "."))
                return host == domain || host.hasSuffix("." + domain)
            }
            for (name, value) in HTTPCookie.requestHeaderFields(with: matching) { request.setValue(value, forHTTPHeaderField: name) }
        }
        let session = URLSession(configuration: ProxyPrefs.shared.routed(.ephemeral))
        defer { session.finishTasksAndInvalidate() }
        return try await session.download(for: request)
    }

    /// Saves the image at an address to the downloads folder.
    func downloadImage(_ address: String, page: PageController? = nil) {
        guard let url = URL(string: address), isWebPage(address: address) else { return }
        Task {
            do {
                let (temporary, response) = try await fetch(url, page: page)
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

    /// Saves the image at an address to the photo library (the first time, the system asks for permission).
    func saveImageToPhotos(_ address: String, page: PageController? = nil) {
        guard let url = URL(string: address), isWebPage(address: address) else { return }
        Task {
            guard let (file, _) = try? await fetch(url, page: page), let data = try? Data(contentsOf: file),
                  UIImage(data: data) != nil else {
                store.toast(t("ios_photos_failed"))
                return
            }
            try? FileManager.default.removeItem(at: file)
            do {
                try await PHPhotoLibrary.shared().performChanges {
                    PHAssetCreationRequest.forAsset().addResource(with: .photo, data: data, options: nil)
                }
                store.toast(t("ios_photos_saved"))
            } catch {
                store.toast(t("ios_photos_failed"))
            }
        }
    }

    // MARK: Files the app writes itself

    /// Starts the record and an empty file of something the app makes itself (a file a page handed over from a `blob:` link,
    /// a PDF of the page). The caller writes the file and then calls `finishOwnFile`.
    func beginOwnFile(suggestedName: String, address: String) -> (id: String, file: URL)? {
        let name = uniqueFileName(suggested: suggestedName, taken: takenNames())
        let file = folder.appendingPathComponent(name)
        guard FileManager.default.createFile(atPath: file.path, contents: nil) else { return nil }
        let id = list.start(fileName: name, address: address)
        store.downloadsChanged()
        return (id, file)
    }

    /// Ends the record of a file made by the app: done, or failed (the file is then removed).
    func finishOwnFile(id: String, file: URL, ok: Bool) {
        list.finish(id: id, state: ok ? .done : .failed)
        if ok {
            store.toast(t("ios_download_saved", file.lastPathComponent))
        } else {
            try? FileManager.default.removeItem(at: file)
        }
        store.downloadsChanged()
    }

    /// Saves `data` as a file of the downloads folder and returns where it is, or nil when it could not be written.
    func save(_ data: Data, suggestedName: String, address: String) -> URL? {
        guard let started = beginOwnFile(suggestedName: suggestedName, address: address) else { return nil }
        let written = (try? data.write(to: started.file, options: .atomic)) != nil
        finishOwnFile(id: started.id, file: started.file, ok: written)
        return written ? started.file : nil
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
