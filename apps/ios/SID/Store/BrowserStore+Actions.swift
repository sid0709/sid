import SwiftUI
import UIKit
import WebKit

/// What the screens and the page menu ask the store to do.
extension BrowserStore {
    // MARK: Settings and data

    /// Saves settings and applies them to the open pages.
    func applySettings(_ new: MobileSettings) {
        library.updateSettings(settings: new)
        updateSettingsCopy()
    }

    /// Deletes what was chosen: the history list, cookies and website data (regular tabs), cached files.
    func clearBrowsingData(history: Bool, siteData: Bool, cache: Bool) async {
        if history {
            library.clearHistory(since: nil)
            libraryChanged()
        }
        let caches: Set<String> = [
            WKWebsiteDataTypeDiskCache, WKWebsiteDataTypeMemoryCache, WKWebsiteDataTypeFetchCache,
            WKWebsiteDataTypeOfflineWebApplicationCache,
        ]
        let all = WKWebsiteDataStore.allWebsiteDataTypes()
        var types = Set<String>()
        if siteData { types.formUnion(all.subtracting(caches)) }
        if cache { types.formUnion(all.intersection(caches)) }
        if !types.isEmpty {
            await WKWebsiteDataStore.default().removeData(ofTypes: types, modifiedSince: .distantPast)
        }
    }

    // MARK: Pasteboard and sharing

    /// Copies the link without tracking parameters and says "Copied".
    func copyLink(_ address: String) {
        UIPasteboard.general.string = shareableLink(address: address)
        toast(t("browser_copied"))
    }

    func copyText(_ text: String) {
        UIPasteboard.general.string = text
        toast(t("browser_copied"))
    }

    func shareLink(_ address: String) {
        let clean = shareableLink(address: address)
        let activities: [UIActivity]? = if syncEnabled() && !state.privateMode && isWebPage(address: clean) {
            [SendTabActivity { [weak self] in
                guard let self, !self.state.privateMode else { return }
                self.overlay = .sendTab(title: "", address: clean)
            }]
        } else {
            nil
        }
        Presenter.share([URL(string: clean) ?? clean], activities: activities)
    }

    func presentShare(_ items: [Any]) { Presenter.share(items) }

    func sharePage() {
        guard let tab = state.active, isWebPage(address: tab.address) else { return }
        shareLink(tab.address)
    }

    func openInSafari() {
        guard let tab = state.active, let url = URL(string: tab.address), isWebPage(address: tab.address) else { return }
        openOutside(url)
    }

    // MARK: The page in front

    func toggleDesktopSite() {
        guard let tab = state.active, let page = pages[tab.id] else { return }
        library.setDesktopSite(address: tab.address, desktop: !library.usesDesktopSite(address: tab.address))
        reload(page)
        libraryChanged()
    }

    func setTextSize(_ percent: UInt32) {
        guard let tab = state.active, let page = pages[tab.id] else { return }
        library.setSiteTextSize(address: tab.address, percent: percent)
        page.setTextSize(percent: library.textSize(address: tab.address))
        libraryChanged()
    }

    func addToReadingList() {
        guard let tab = state.active else { return }
        let title = tab.title.isEmpty ? displayHost(address: tab.address) : tab.title
        if library.addToReadingList(title: title, address: tab.address) {
            libraryChanged()
            toast(t("browser_reading_added"))
        } else {
            toast(t("browser_reading_exists"))
        }
    }

    func downloadImage(_ address: String) {
        downloads.downloadImage(address, page: activePage)
    }

    func saveImageToPhotos(_ address: String) {
        downloads.saveImageToPhotos(address, page: activePage)
    }

    // MARK: Downloads (the list is `downloadList`; the files are in a folder the app owns)

    /// Where the file of a record is (it may not be there any more).
    func downloadFileURL(_ item: MobileDownload) -> URL { downloads.fileURL(item) }

    /// Stops a running download; its record becomes cancelled.
    func cancelDownload(_ id: String) { downloads.cancel(id) }

    /// Deletes the file and the record.
    func removeDownload(_ item: MobileDownload) { downloads.remove(item) }

    /// Deletes the files and the records of the downloads that are not running.
    func clearFinishedDownloads() { downloads.clearFinished() }

    // MARK: From other apps

    /// A link from another app: in the start page tab if that is in front, else in a new regular tab.
    func openExternal(_ address: String) {
        guard isWebPage(address: address) else { return }
        overlay = nil
        if let tab = state.active, tab.isStartPage, !tab.private {
            openInActive(address)
        } else {
            openTab(address, inPrivate: false)
        }
    }

    /// Text from another app: an address opens, anything else is searched for.
    func openExternalText(_ text: String) {
        let address = library.addressFor(input: text.trimmingCharacters(in: .whitespacesAndNewlines), private: false)
        openExternal(address)
    }

    /// Everything the system opens the app with: web links (the app can be the default browser), `sid://` links (the
    /// share extension and shortcuts) and HTML files (a bookmarks export).
    func handleIncoming(_ url: URL) {
        let scheme = url.scheme?.lowercased() ?? ""
        switch scheme {
        case "http", "https":
            openExternal(url.absoluteString)
        case "sid":
            let items = URLComponents(url: url, resolvingAgainstBaseURL: false)?.queryItems ?? []
            func value(_ name: String) -> String? { items.first { $0.name == name }?.value }
            switch url.host?.lowercased() {
            case "open": if let address = value("url") { openExternal(address) }
            case "search":
                if let words = value("q"), !words.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                    openExternalText(words)
                } else {
                    startTyping()
                }
            case "new-tab": overlay = nil; openTab("", inPrivate: false)
            case "new-private-tab": overlay = nil; openTab("", inPrivate: true)
            case "scan": overlay = nil; input.startScan()
            case "voice": overlay = nil; input.startVoice()
            default: break
            }
        case "file":
            offerBookmarksFile(url)
        default:
            break
        }
    }

    /// An empty search (the search widget): the regular start page in front, or a new regular tab, with the address field
    /// open for typing. The field is asked for a moment later, once the tab is on the screen (a tab that comes forward
    /// closes the field).
    func startTyping() {
        overlay = nil
        if !(state.active.map { $0.isStartPage && !$0.private } ?? false) { openTab("", inPrivate: false) }
        Task { @MainActor [weak self] in
            try? await Task.sleep(for: .milliseconds(300))
            self?.requestAddressFocus()
        }
    }

    /// A web page the system hands over by activity (handoff, a link from Spotlight or Siri).
    func handleActivity(_ activity: NSUserActivity) {
        if let url = activity.webpageURL { handleIncoming(url) }
    }

    /// A bookmarks file another app handed over: asks before adding what is in it.
    func offerBookmarksFile(_ url: URL) {
        let scoped = url.startAccessingSecurityScopedResource()
        defer { if scoped { url.stopAccessingSecurityScopedResource() } }
        guard let data = try? Data(contentsOf: url, options: .mappedIfSafe), data.count <= 8 * 1024 * 1024,
              let html = String(data: data, encoding: .utf8) ?? String(data: data, encoding: .isoLatin1),
              html.localizedCaseInsensitiveContains("NETSCAPE-Bookmark-file") else {
            toast(t("browser_file_unsupported"))
            return
        }
        let name = String(url.deletingPathExtension().lastPathComponent.prefix(60))
        pendingImport = PendingImport(name: name.isEmpty ? t("browser_import_source") : name, html: html)
    }

    func confirmImport(_ pending: PendingImport) {
        guard pendingImport?.id == pending.id else { return }
        pendingImport = nil
        let result = library.importBookmarksHtml(html: pending.html, source: pending.name)
        libraryChanged()
        toast(tplural("browser_import_added", Int(result.added)))
    }

    func cancelImport(_ pending: PendingImport) {
        if pendingImport?.id == pending.id { pendingImport = nil }
    }
}
