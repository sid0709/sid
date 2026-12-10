import Combine
import SwiftUI
import WebKit

/// What a tool shows while it works: the glass pill over the page (`PageToolsLayer`).
struct PageToolJob: Equatable {
    enum Kind { case pdf, screenshot, blob }
    let kind: Kind
    var text: String
    /// 0...1, or nil while the length of the work is not known.
    var progress: Double?
}

/// The tools of the page in front: print and PDF, full-page screenshots, link previews, downloads of `blob:` files, cookie
/// banners, the warning about dangerous sites. The store owns one (`BrowserStore.tools`); the views of the tools are in this
/// folder.
@MainActor
final class PageTools: ObservableObject {
    unowned let store: BrowserStore
    let prefs = PageToolsPrefs.shared

    /// What is being made now (a PDF, a screenshot, a file from a `blob:` link); nil when nothing is.
    @Published private(set) var job: PageToolJob?

    /// The compiled rules that hide cookie banners, once WebKit has them.
    private(set) var cookieRules: WKContentRuleList?
    private lazy var blobs = BlobReceiver(store: store)
    private var observation: AnyCancellable?

    init(store: BrowserStore) {
        self.store = store
        observation = prefs.$hideCookieBanners.dropFirst().sink { [weak self] on in
            Task { @MainActor in self?.applyCookieRules(enabled: on) }
        }
    }

    /// Starts what takes time: compiling the cookie banner rules (WebKit keeps them, so only the first launch waits).
    func start() {
        Task {
            cookieRules = await CookieBanners.compile()
            applyCookieRules(enabled: prefs.hideCookieBanners)
        }
    }

    // MARK: What the page scripts send

    /// A page script posted to one of this feature's channels. True when it was one of them.
    func receive(_ message: WKScriptMessage, from page: PageController) -> Bool {
        guard message.name == BlobReceiver.channel else { return false }
        blobs.receive(message.body, from: page)
        return true
    }

    /// The progress of a file a page hands over; nil ends it. A PDF or a screenshot in the making keeps the pill.
    func report(job next: PageToolJob?) {
        if let next {
            if job == nil || job?.kind == .blob { job = next }
        } else if job?.kind == .blob {
            job = nil
        }
    }

    // MARK: Cookie banners

    /// The rules for the web view of a new tab: none while the setting is off or WebKit has not compiled them yet.
    var cookieRulesForNewPage: WKContentRuleList? { prefs.hideCookieBanners ? cookieRules : nil }

    /// `prepareBlocking` took every rule list off a page and put the blocker's back: the cookie rules go back too.
    func addCookieRules(to controller: WKUserContentController) {
        if prefs.hideCookieBanners, let list = cookieRules { controller.add(list) }
    }

    /// Puts the cookie rules on every open page, or takes them off. A page shows the change from its next load.
    func applyCookieRules(enabled: Bool) {
        guard let list = cookieRules else { return }
        for page in store.pages.values {
            let controller = page.webView.configuration.userContentController
            controller.remove(list)
            if enabled { controller.add(list) }
        }
    }

    // MARK: Print, PDF, screenshot

    /// Opens the system's print sheet for the page in front.
    func printPage() {
        guard let page = store.activePage else { return }
        page.printPage(jobName: documentName(of: page))
    }

    /// Saves the page in front as a PDF and offers it for sharing. A private tab leaves no record: its file is only for the
    /// share sheet.
    func savePDF() {
        guard job == nil, let page = store.activePage else { return }
        let address = page.webView.url?.absoluteString ?? ""
        let name = pageFileName(title: page.webView.title ?? "", address: address, extension: "pdf")
        run(.pdf, t("ios_pt_pdf_making")) { [self] in
            guard let data = await page.pdfData() else {
                store.toast(t("ios_pt_failed"))
                return
            }
            if page.isPrivate {
                let file = FileManager.default.temporaryDirectory.appendingPathComponent(name)
                guard (try? data.write(to: file, options: .atomic)) != nil else {
                    store.toast(t("ios_pt_failed"))
                    return
                }
                Presenter.share([file])
            } else if let file = store.downloads.save(data, suggestedName: name, address: address) {
                Presenter.share([file])
            } else {
                store.toast(t("ios_pt_failed"))
            }
        }
    }

    /// Makes one picture of the whole page, however long, and offers it for sharing (and saving to Photos or Files).
    func fullPageScreenshot() {
        guard job == nil, let page = store.activePage else { return }
        run(.screenshot, t("ios_pt_shot_making")) { [self] in
            guard let image = await page.fullPageImage() else {
                store.toast(t("ios_pt_failed"))
                return
            }
            Presenter.share([image])
        }
    }

    private func documentName(of page: PageController) -> String {
        let title = page.webView.title ?? ""
        if !title.isEmpty { return title }
        return displayHost(address: page.webView.url?.absoluteString ?? "")
    }

    /// Shows the pill while `work` runs.
    private func run(_ kind: PageToolJob.Kind, _ text: String, work: @escaping @MainActor () async -> Void) {
        job = PageToolJob(kind: kind, text: text, progress: nil)
        Task {
            await work()
            job = nil
        }
    }
}

/// The scripts of the page tools (`ScriptRegistry` installs them on every web view).
enum PageToolsScripts {
    static var all: [PageScript] { [BlobScript.script, CookieBanners.unlockScript] }
}
