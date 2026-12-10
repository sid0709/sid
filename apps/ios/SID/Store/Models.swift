import Foundation

/// What is drawn over the browser screen.
enum Overlay: Identifiable, Hashable {
    case tabs, bookmarks, history, readingList, downloads, settings, remoteTabs
    case sendTab(title: String, address: String)

    var id: Self { self }
}

/// A link or an image under a finger that stayed on it.
struct LinkTarget: Identifiable, Equatable {
    let id = UUID()
    var link: String?
    var image: String?
    var text: String
    var isPrivate: Bool
}

/// A download that waits for the person's word because the file may be harmful. WebKit must be told either way,
/// and only once, so the answer is kept here.
final class PendingDownload: Identifiable {
    let id = UUID()
    let fileName: String
    let host: String
    let warning: MobileDownloadWarning
    private let confirm: () -> Void
    private let cancel: () -> Void
    private var answered = false

    init(fileName: String, host: String, warning: MobileDownloadWarning, confirm: @escaping () -> Void, cancel: @escaping () -> Void) {
        self.fileName = fileName
        self.host = host
        self.warning = warning
        self.confirm = confirm
        self.cancel = cancel
    }

    func answer(accepted: Bool) {
        guard !answered else { return }
        answered = true
        if accepted { confirm() } else { cancel() }
    }
}

/// A bookmarks file another app handed over, waiting for the person's word.
struct PendingImport: Identifiable {
    let id = UUID()
    let name: String
    let html: String
}

/// A site asking for the camera or the microphone, waiting for the person's word.
struct PermissionAsk: Identifiable {
    let id = UUID()
    let pageID: UInt64
    let host: String
    let permissions: [MobilePermission]
    let canRemember: Bool
    /// `(allow, remember)`
    let decide: (Bool, Bool) -> Void
}

/// What went wrong with a page load, in words a person understands.
enum ErrorKind {
    case offline, notFound, timeout, connectionFailed, secureConnection, tooManyRedirects
    case unsupportedScheme, badAddress, other
}

/// Where the find bar stands: the words, and whether the page has them.
struct FindState: Equatable {
    var query = ""
    /// False after a search that found nothing.
    var matched = true
    /// Which match the person is at (1...`total`) and how many there are, when the page can count them; 0 when it cannot.
    var index = 0
    var total = 0
    /// There are more matches than the count goes to.
    var capped = false
}
