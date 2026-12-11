import Foundation

/// A page the person watches for changes (Settings lists them). Only regular tabs' pages are ever watched.
struct WatchedPage: Codable, Equatable, Identifiable, Sendable {
    let id: UUID
    var address: String
    var title: String
    /// The part of the page that is watched; nil for the whole page.
    var part: WatchedPart?
    /// The hash of what the last check compared: the page's squeezed text, or the part's (empty when it was not found).
    var hash: String
    /// The browser's own user agent when the watch began, so that the site answers the check as it answered the page.
    var userAgent: String
    let added: Date
    var lastChecked: Date?
    /// When the page last changed, or the watch began. A watch with no change for `quietLimit` stops by itself.
    var lastChange: Date
    /// A change that has not been opened yet.
    var unseenChange: Bool
    /// Stopped by itself after `quietLimit` without a change; kept in the list until the person removes it.
    var stopped: Bool

    /// Thirty days.
    static let quietLimit: TimeInterval = 30 * 24 * 60 * 60

    /// The page's name for lists and notifications: its title, else its site.
    var name: String { title.isEmpty ? displayHost(address: address) : title }
}

/// What one check found.
struct WatchCheck: Sendable {
    let hash: String
    let part: WatchedPart?
}

/// The watched pages on disk: `page-watch.json` next to the library, written whole each time (the list is short).
enum WatchFile {
    static var url: URL {
        let base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
        let folder = base.appendingPathComponent("SID", isDirectory: true)
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        return folder.appendingPathComponent("page-watch.json")
    }

    static func load() -> [WatchedPage] {
        guard let data = try? Data(contentsOf: url) else { return [] }
        let decoder = JSONDecoder()
        decoder.dateDecodingStrategy = .iso8601
        return (try? decoder.decode([WatchedPage].self, from: data)) ?? []
    }

    static func save(_ pages: [WatchedPage]) {
        let encoder = JSONEncoder()
        encoder.dateEncodingStrategy = .iso8601
        guard let data = try? encoder.encode(pages) else { return }
        try? data.write(to: url, options: [.atomic, .completeFileProtectionUntilFirstUserAuthentication])
    }

    /// One check of `page`: its text now, and the hash of the part of it that is watched. Nil when it could not be read.
    static func check(_ page: WatchedPage, session: URLSession) async -> WatchCheck? {
        guard let text = await WatchFetch.pageText(address: page.address, userAgent: page.userAgent, session: session) else {
            return nil
        }
        guard var part = page.part else { return WatchCheck(hash: WatchText.hash(text), part: nil) }
        let region = WatchText.region(of: part, in: text)
        if let region { part.text = region }
        return WatchCheck(hash: WatchText.hash(region ?? ""), part: part)
    }
}
