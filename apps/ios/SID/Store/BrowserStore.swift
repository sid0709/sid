import Combine
import SwiftUI
import UIKit
import WebKit

/// The browser's state holder. Rust owns the tabs, bookmarks, history and settings (the bridge objects below);
/// this class owns one web view per tab (`PageController`) and turns what they report into published state.
@MainActor
final class BrowserStore: ObservableObject {
    let browser: MobileBrowser
    let library: MobileLibrary
    let shields: MobileShields
    let https: MobileHttps
    let downloadList: MobileDownloads
    let sync: MobileSync
    let account: AccountController

    /// The tabs of the set in front, the tab in front, private mode.
    @Published private(set) var state: MobileState
    /// What `library.settings()` said after the last `applySettings`.
    @Published private(set) var settings: MobileSettings
    /// Counts up whenever the app changed bookmarks, history, the reading list, shortcuts or site permissions.
    @Published private(set) var libraryVersion = 0
    /// Counts up whenever the downloads list changed.
    @Published private(set) var downloadsVersion = 0
    /// Counts up whenever settings, the blocker's lists or its choices changed.
    @Published private(set) var settingsVersion = 0
    /// The blocker's lists are being downloaded or compiled now.
    @Published private(set) var listsUpdating = false
    /// A short message shown over the page for a moment.
    @Published private(set) var toastText: String?
    /// Small pictures of the pages, for the tab switcher.
    @Published private(set) var previews: [UInt64: UIImage] = [:]
    /// Tabs whose site's certificate was refused.
    @Published private(set) var certificateErrors: Set<UInt64> = []

    /// What is drawn over the browser screen now.
    @Published var overlay: Overlay?
    /// The page Settings opens on next time it opens (the first-run sign-in asks for the account's), then forgotten.
    var settingsSection: SettingsSection?
    /// The find bar, when it is open.
    @Published var find: FindState?
    /// Counts up when something outside the address bar (a keyboard shortcut) asks to type an address.
    @Published private(set) var addressFocusRequests = 0
    /// A link or an image the person pressed on.
    @Published var linkTarget: LinkTarget?
    @Published var pendingDownload: PendingDownload?
    @Published var pendingImport: PendingImport?
    @Published private(set) var permissionAsk: PermissionAsk?

    /// One page per tab, made when the tab is first shown and kept until it closes.
    private(set) var pages: [UInt64: PageController] = [:]
    private var privateStore: WKWebsiteDataStore?
    private var savedSession: String
    private var toastToken = 0
    private var permissionQueue: [PermissionAsk] = []
    private(set) var ruleLists: [WKContentRuleList] = []
    private var ruleRevision = 0
    var currentRuleRevision: Int { ruleRevision }
    private let network = NetworkMonitor()
    private var sceneIsActive = false

    private static let sessionKey = "sid.browser.session"

    private(set) lazy var downloads = DownloadsController(list: downloadList, store: self)
    private lazy var updater = ShieldsUpdater(shields: shields, store: self)

    /// What page scripts post to their channels (`PageScripts.swift`).
    let scriptRouter = PageScriptRouter()
    /// The reading tools: find with a count, reader mode, translation, read aloud (`UI/ReadingTools`).
    private(set) lazy var reading = ReadingTools(store: self)
    /// The page tools: print and PDF, full-page screenshots, link previews, downloads of `blob:` files, cookie banners, the
    /// warning about dangerous sites (`UI/PageTools`).
    private(set) lazy var tools = PageTools(store: self)
    /// What the tabs remember besides Rust's model: groups, when each was last used, archived tabs, the lock of the private
    /// set (`Store/TabExtras`).
    private(set) lazy var tabExtras = TabExtras(store: self)
    /// Saved passwords, addresses and cards, behind Face ID (`Store/Vault`).
    private(set) lazy var vault = Vault(store: self)
    /// Voice search and the code scanner (`UI/Input`).
    private(set) lazy var input = InputTools(store: self)
    /// Pages watched for changes (`UI/PageWatch`).
    private(set) lazy var watch = PageWatch(store: self)
    /// Web extensions, iOS 18.4 and later (`UI/Extensions`).
    private(set) lazy var extensions = WebExtensions(store: self)

    init() {
        let support = Self.supportDirectory()
        let session = UserDefaults.standard.string(forKey: Self.sessionKey) ?? ""
        browser = MobileBrowser(session: session)
        library = MobileLibrary(path: support.appendingPathComponent("library.json").path)
        let shieldsFolder = support.appendingPathComponent("shields", isDirectory: true)
        try? FileManager.default.createDirectory(at: shieldsFolder, withIntermediateDirectories: true)
        shields = MobileShields(folder: shieldsFolder.path)
        https = MobileHttps()
        downloadList = MobileDownloads(path: support.appendingPathComponent("downloads.json").path)
        sync = MobileSync()
        account = AccountController(sync: sync)
        state = browser.state()
        settings = library.settings()
        savedSession = session
        scriptRouter.onMessage = { [weak self] message in self?.receive(message) }
        refresh()
        updater.start()
        tools.start()
    }

    /// Where the library, the blocker's lists and the downloads list are kept.
    private static func supportDirectory() -> URL {
        let base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
        let folder = base.appendingPathComponent("SID", isDirectory: true)
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        return folder
    }

    // MARK: What the app looks like

    var preferredScheme: ColorScheme? {
        switch settings.theme {
        case .system: return nil
        case .light: return .light
        case .dark: return .dark
        }
    }

    /// Whether the app draws dark now (the person's choice, or the system's).
    var isDark: Bool {
        switch settings.theme {
        case .dark: return true
        case .light: return false
        case .system: return Presenter.isDark
        }
    }

    var isOnline: Bool { network.isOnline }
    var activePage: PageController? { state.active.flatMap { pages[$0.id] } }

    // MARK: Tabs

    /// Reads the model again, makes sure the tab in front has a page, and saves the session.
    func refresh() {
        let next = browser.state()
        if let active = next.active { ensurePage(for: active) }
        let privacyChanged = next.privateMode != state.privateMode
        if next != state { state = next }
        if privacyChanged && sceneIsActive { refreshAccountForeground() }
        let session = browser.session()
        if session != savedSession {
            savedSession = session
            UserDefaults.standard.set(session, forKey: Self.sessionKey)
        }
        tabExtras.stateChanged()
    }

    @discardableResult
    private func ensurePage(for tab: MobileTab) -> PageController? {
        if let page = pages[tab.id] {
            if page.needsReload {
                page.needsReload = false
                reload(page)
            }
            return page
        }
        if tab.isStartPage { return nil }
        let page = makePage(id: tab.id, isPrivate: tab.private, configuration: nil)
        load(page, tab.address)
        return page
    }

    func makePage(id: UInt64, isPrivate: Bool, configuration: WKWebViewConfiguration?) -> PageController {
        let configuration = configuration ?? WebConfiguration.make(
            dataStore: dataStore(isPrivate: isPrivate), router: scriptRouter, cookieRules: tools.cookieRulesForNewPage)
        if !isPrivate { extensions.attach(to: configuration) }
        let page = PageController(tabID: id, isPrivate: isPrivate, configuration: configuration, host: self)
        pages[id] = page
        return page
    }

    private func dataStore(isPrivate: Bool) -> WKWebsiteDataStore {
        guard isPrivate else { return ProxyPrefs.shared.attached(.default()) }
        if let store = privateStore { return store }
        let store = ProxyPrefs.shared.attached(WKWebsiteDataStore.nonPersistent())
        privateStore = store
        return store
    }

    /// Loads an address in a tab's page: HTTPS first, no error page in the way.
    func load(_ page: PageController, _ address: String) {
        page.errorAddress = nil
        let secure = https.upgrade(tab: page.tabID, address: address, enabled: settings.httpsOnly)
        page.lastUpgrade = secure
        let target = secure ?? address
        prepareBlocking(page, for: target)
        page.load(target)
    }

    @discardableResult
    func openTab(_ address: String = "", inPrivate: Bool? = nil, background: Bool = false) -> UInt64? {
        let inPrivate = inPrivate ?? state.privateMode
        if !background { closeFindBar() }
        capturePreview()
        let id = browser.open(address: address, private: inPrivate, background: background)
        if background && isWebPage(address: address) {
            let page = makePage(id: id, isPrivate: inPrivate, configuration: nil)
            load(page, address)
        }
        if !background { overlay = nil }
        refresh()
        return id
    }

    func selectTab(_ id: UInt64) {
        capturePreview()
        closeFindBar()
        browser.select(id: id)
        refresh()
    }

    func closeTab(_ id: UInt64) {
        let wasPrivate = pages[id]?.isPrivate ?? state.tabs.first { $0.id == id }?.private ?? false
        discard(id)
        browser.close(id: id)
        refresh()
        if wasPrivate && state.privateCount == 0 { privateStore = nil }
    }

    /// Closes every tab of the set in front (a regular set keeps one new tab).
    func closeAllTabs() {
        let wasPrivate = state.privateMode
        for tab in state.tabs { discard(tab.id) }
        browser.closeAll(private: wasPrivate)
        refresh()
        if wasPrivate { privateStore = nil }
    }

    func reopenClosedTab(index: UInt32) {
        guard browser.reopenClosedAt(index: index) != nil else { return }
        refresh()
    }

    func setPrivateMode(_ on: Bool) {
        capturePreview()
        closeFindBar()
        browser.setPrivateMode(private: on)
        refresh()
    }

    func moveTab(_ id: UInt64, before target: UInt64) {
        _ = browser.moveBefore(id: id, target: target)
        refresh()
    }

    func duplicateTab(_ id: UInt64) {
        _ = browser.duplicate(id: id)
        refresh()
    }

    private func discard(_ id: UInt64) {
        if state.active?.id == id { closeFindBar() }
        if let page = pages.removeValue(forKey: id) {
            cancelPermissions(of: page)
            page.teardown()
        }
        previews.removeValue(forKey: id)
        certificateErrors.remove(id)
        https.forgetTab(tab: id)
        reading.tabClosed(id)
    }

    /// A small picture of the page in front, for the tab switcher: WebKit's snapshot, which comes in a moment, or `atOnce`
    /// the screen as it is now (as the switcher opens, so that its card, and the page shrinking into it, show it). True
    /// when the picture was taken at once.
    @discardableResult
    func capturePreview(atOnce: Bool = false) -> Bool {
        guard let tab = state.active, let page = pages[tab.id] else { return false }
        if tab.isStartPage && !tab.loading {
            previews.removeValue(forKey: tab.id)
            return false
        }
        // (WebKit's snapshot follows also when the page cannot be drawn at once.)
        if atOnce, let image = page.screenPicture() {
            previews[tab.id] = image
            return true
        }
        Task {
            if let image = await page.snapshot(), pages[tab.id] === page { previews[tab.id] = image }
        }
        return false
    }

    // MARK: Navigation

    /// Text typed in the address bar: an address, or a search with the chosen engine.
    func navigate(_ input: String) {
        guard let tab = state.active else { return }
        let address = library.addressFor(input: input, private: tab.private)
        guard isWebPage(address: address) else { return }
        openInActive(address)
    }

    /// Loads an address in the tab in front. The screen that asks closes itself first.
    func openInActive(_ address: String) {
        overlay = nil
        guard let tab = state.active else {
            openTab(address)
            return
        }
        let page = pages[tab.id] ?? makePage(id: tab.id, isPrivate: tab.private, configuration: nil)
        // Show the address at once, before WebKit reports the load.
        browser.committed(id: tab.id, address: address, title: "", loading: true, back: tab.canGoBack, forward: tab.canGoForward)
        load(page, address)
        refresh()
    }

    func goBack() {
        guard let page = activePage, page.webView.canGoBack else { return }
        page.historyAsked()
        sidHaptic(.medium)
        page.webView.goBack()
    }

    func goForward() {
        guard let page = activePage, page.webView.canGoForward else { return }
        page.historyAsked()
        sidHaptic(.medium)
        page.webView.goForward()
    }

    func reloadOrStop() {
        guard let tab = state.active, let page = pages[tab.id] else { return }
        sidHaptic(.medium)
        if tab.loading {
            page.webView.stopLoading()
            pageChanged(page)
        } else {
            reload(page)
        }
    }

    // MARK: Finding in the page (the reading tools do the work)

    func openFind() { reading.openFind() }
    func findQuery(_ text: String, backwards: Bool = false) { reading.findQuery(text, backwards: backwards) }
    func closeFindBar() { reading.closeFindBar() }

    // MARK: Small things the views call

    func markCertificateRefused(_ id: UInt64) { certificateErrors.insert(id) }
    func clearCertificateRefusal(_ id: UInt64) { certificateErrors.remove(id) }
    func libraryChanged() { libraryVersion += 1 }
    func requestAddressFocus() { addressFocusRequests += 1 }

    /// Reads the settings again after the bridge changed them, and applies them to the open pages.
    func updateSettingsCopy() {
        settings = library.settings()
        for page in pages.values {
            if let address = page.webView.url?.absoluteString { page.setTextSize(percent: library.textSize(address: address)) }
        }
        settingsVersion += 1
    }
    func downloadsChanged() { downloadsVersion += 1 }
    func setListsUpdating(_ on: Bool) {
        listsUpdating = on
        settingsVersion += 1
    }

    func toast(_ text: String) {
        toastText = text
        toastToken += 1
        let token = toastToken
        UIAccessibility.post(notification: .announcement, argument: text)
        Task {
            try? await Task.sleep(for: .seconds(2.5))
            if toastToken == token { toastText = nil }
        }
    }

    func ask(_ download: PendingDownload) {
        pendingDownload?.answer(accepted: false)
        pendingDownload = download
    }

    func answerDownload(_ download: PendingDownload, accepted: Bool) {
        download.answer(accepted: accepted)
        if pendingDownload?.id == download.id { pendingDownload = nil }
    }

    /// The alert went away without a button (the system closed it): the download is refused.
    func dismissDownloadPrompt() {
        if let pending = pendingDownload { answerDownload(pending, accepted: false) }
    }

    // MARK: Permissions of sites

    func enqueue(_ ask: PermissionAsk) {
        permissionQueue.append(ask)
        if permissionAsk == nil { permissionAsk = permissionQueue.first }
    }

    func answer(_ ask: PermissionAsk, allow: Bool, remember: Bool) {
        guard permissionQueue.first?.id == ask.id else { return }
        permissionQueue.removeFirst()
        permissionAsk = permissionQueue.first
        ask.decide(allow, remember)
    }

    private func cancelPermissions(of page: PageController) {
        // A page that goes away takes its questions with it. WebKit insists that every request is answered, so
        // each one gets a "no".
        let doomed = permissionQueue.filter { $0.pageID == page.tabID }
        guard !doomed.isEmpty else { return }
        permissionQueue.removeAll { $0.pageID == page.tabID }
        permissionAsk = permissionQueue.first
        for ask in doomed { ask.decide(false, false) }
    }

    // MARK: Blocking

    func setRuleLists(_ lists: [WKContentRuleList]) {
        ruleLists = lists
        ruleRevision += 1
        for page in pages.values { prepareBlocking(page, for: page.webView.url?.absoluteString ?? "") }
        settingsVersion += 1
    }

    func setShieldsEnabled(_ enabled: Bool) {
        shields.setEnabled(enabled: enabled)
        settingsVersion += 1
        for page in pages.values { prepareBlocking(page, for: page.webView.url?.absoluteString ?? "") }
        if let page = activePage { reload(page) }
    }

    /// Turns blocking on or off for the site of `address`.
    func setSiteBlocking(_ address: String, blocks: Bool) {
        shields.setSiteBlocking(address: address, blocks: blocks)
        settingsVersion += 1
        for page in pages.values { prepareBlocking(page, for: page.webView.url?.absoluteString ?? "") }
        if let page = activePage, page.webView.url != nil { reload(page) }
    }

    func updateShieldsNow() { updater.updateNow() }

    /// Whether the blocking engine is at work, loading it the first time (`BrowserStore+Blocked.swift`).
    func blockingEngineReady() async -> Bool { await updater.engineReady() }

    // MARK: Scene

    func sceneBecameActive() {
        updater.updateIfDue()
        sceneIsActive = true
        refreshAccountForeground()
        tabExtras.sceneBecameActive()
    }

    private func refreshAccountForeground() {
        if state.privateMode {
            account.pauseForeground()
            return
        }
        account.start(library: library, vault: vault, tabs: { [weak self] in
            guard let self, !state.privateMode else { return nil }
            return browser.syncTabs()
        }, libraryChanged: { [weak self] in self?.accountLibraryChanged() })
    }

    func refreshAccount() async {
        guard !state.privateMode else { return }
        await account.resume()
        await account.refresh(tabs: browser.syncTabs())
    }

    func accountLibraryChanged() { libraryVersion += 1 }

    func refreshAccountInBackground() async {
        guard !state.privateMode else { return }
        if await account.backgroundRefresh(library: library) { accountLibraryChanged() }
    }

    func sceneLeftForeground() {
        sceneIsActive = false
        account.stop()
        capturePreview()
        refresh()
        tabExtras.sceneLeftForeground()
        vault.lock()
    }
}
