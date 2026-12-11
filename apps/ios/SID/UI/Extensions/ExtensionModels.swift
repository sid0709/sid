import Foundation

/// An extension the person added. Its files are kept in `Extensions/<file>` (a folder, or a zip WebKit reads as it is) next
/// to the library; WebKit keeps what the extension stores itself, and this is what the person decided.
struct InstalledExtension: Codable, Equatable, Identifiable, Sendable {
    /// The context's unique identifier: what WebKit files the extension's own storage under.
    let id: String
    let file: String
    var name: String
    var version: String
    var enabled: Bool
    /// On every site it asks for, or only on `sites`.
    var allSites: Bool
    /// The hosts the person allowed it on (used when not `allSites`).
    var sites: [String]
    /// Permissions and site patterns it asked for later (`permissions.request`) and the person allowed.
    var extraPermissions: [String]
    var extraPatterns: [String]
}

/// An extension read from what the person picked, waiting for their yes (the install question lists what it asks for).
struct PendingExtension: Identifiable {
    let id: String
    let file: String
    let name: String
    let version: String
    let permissions: [String]
    let sites: [String]
    let problems: [String]
    /// The `WKWebExtension` (iOS 18.4 and later), kept without naming its type.
    let reading: AnyObject
}

/// What the Settings sheet of one extension shows.
struct ExtensionDetails {
    let description: String
    let permissions: [String]
    let sites: [String]
    let problems: [String]
    let hasOptionsPage: Bool
}

/// The files: the extensions' folder and the list of what was added (`extensions.json`).
enum ExtensionFiles {
    private static var base: URL {
        let root = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
        return root.appendingPathComponent("SID", isDirectory: true)
    }

    static var folder: URL {
        let folder = base.appendingPathComponent("Extensions", isDirectory: true)
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        return folder
    }

    private static var list: URL { base.appendingPathComponent("extensions.json") }

    static func load() -> [InstalledExtension] {
        guard let data = try? Data(contentsOf: list) else { return [] }
        return (try? JSONDecoder().decode([InstalledExtension].self, from: data)) ?? []
    }

    static func save(_ items: [InstalledExtension]) {
        guard let data = try? JSONEncoder().encode(items) else { return }
        try? FileManager.default.createDirectory(at: base, withIntermediateDirectories: true)
        try? data.write(to: list, options: [.atomic])
    }

    /// Copies what the person picked (a folder, or a zip) into the extensions' folder under `id`, and returns its name there.
    static func copyIn(_ picked: URL, id: String) throws -> String {
        let scoped = picked.startAccessingSecurityScopedResource()
        defer { if scoped { picked.stopAccessingSecurityScopedResource() } }
        let isFolder = (try? picked.resourceValues(forKeys: [.isDirectoryKey]).isDirectory) == true
        let name = isFolder ? id : id + ".zip"
        let target = folder.appendingPathComponent(name, isDirectory: isFolder)
        try? FileManager.default.removeItem(at: target)
        try FileManager.default.copyItem(at: picked, to: target)
        return name
    }

    static func delete(_ file: String) {
        try? FileManager.default.removeItem(at: folder.appendingPathComponent(file))
    }
}
