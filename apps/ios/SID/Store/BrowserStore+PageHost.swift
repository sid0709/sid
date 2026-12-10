import UIKit
import WebKit

/// What the pages (web views) ask of the store.
extension BrowserStore: PageHost {
    private func live(_ page: PageController) -> Bool { pages[page.tabID] === page }

    func pageChanged(_ page: PageController) {
        guard live(page) else { return }
        let view = page.webView
        let address = view.url?.absoluteString ?? ""
        var title = view.title ?? ""
        // Before its first commit a web view has no address or title: the model keeps what it has, and still hears
        // that the load is over (a load that never commits, Stop, a download).
        if address.isEmpty, let known = state.tabs.first(where: { $0.id == page.tabID }) { title = known.title }
        browser.committed(
            id: page.tabID, address: address, title: title, loading: view.isLoading,
            back: view.canGoBack, forward: view.canGoForward
        )
        refresh()
        // Pages open at the text size of their site.
        if !address.isEmpty {
            let size = CGFloat(library.textSize(address: address)) / 100
            if abs(view.pageZoom - size) > 0.001 { view.pageZoom = size }
        }
        // Some pages name themselves after the visit was recorded.
        if !page.isPrivate, !address.isEmpty, page.visitAddress == address, !title.isEmpty, title != page.visitTitle {
            page.visitTitle = title
            _ = library.retitleVisit(title: title, address: address)
        }
    }

    func pageStarted(_ page: PageController, url: String) {
        guard live(page) else { return }
        page.visitAddress = nil
        page.visitTitle = ""
        if url != page.errorAddress { clearCertificateRefusal(page.tabID) }
        reading.pageStarted(page)
        pageChanged(page)
    }

    func pageFinished(_ page: PageController, url: String) {
        guard live(page) else { return }
        page.lastUpgrade = nil
        pageChanged(page)
        reading.pageFinished(page)
        let address = page.webView.url?.absoluteString ?? url
        // A private tab leaves no visit, and an error page is not one.
        guard !page.isPrivate, page.errorAddress == nil, isWebPage(address: address) else { return }
        let title = page.webView.title ?? ""
        if library.recordVisit(title: title, address: address) {
            page.visitAddress = address
            page.visitTitle = title
            libraryChanged()
        }
    }

    func reload(_ page: PageController) {
        guard live(page) else { return }
        // An error page cannot be reloaded (it is a page of its own): the address it stands for is asked for again.
        if let failed = page.errorAddress {
            load(page, failed)
        } else if page.webView.url == nil, let tab = state.tabs.first(where: { $0.id == page.tabID }) {
            load(page, tab.address)
        } else {
            page.webView.reload()
        }
    }

    func upgrade(_ page: PageController, url: String) -> String? {
        https.upgrade(tab: page.tabID, address: url, enabled: settings.httpsOnly)
    }

    func wantsDesktop(_ url: String) -> Bool { library.usesDesktopSite(address: url) }

    func prepareBlocking(_ page: PageController, for url: String) {
        let wanted = !ruleLists.isEmpty && shields.blockingFor(address: url)
        guard wanted != page.blockingApplied || (wanted && page.rulesRevision != currentRuleRevision) else { return }
        let controller = page.webView.configuration.userContentController
        controller.removeAllContentRuleLists()
        if wanted { ruleLists.forEach { controller.add($0) } }
        tools.addCookieRules(to: controller)
        page.blockingApplied = wanted
        page.rulesRevision = currentRuleRevision
    }

    func loadFailed(_ page: PageController, failingURL: String, error: NSError) {
        guard live(page) else { return }
        // A certificate error already has its page; the failure that follows it is the same one.
        if WebErrors.secureCodes.contains(error.code), page.errorAddress == failingURL { return }
        let kind = WebErrors.kind(code: error.code, online: isOnline)
        if kind == .secureConnection { markCertificateRefused(page.tabID) }
        // An address that was asked for over HTTPS first and did not answer: offer the HTTP one once.
        let httpAddress = https.fallback(tab: page.tabID, failed: failingURL)
        let proceed = httpAddress.flatMap { https.offerHttp(tab: page.tabID, httpAddress: $0) }
        let text = ErrorPages.text(kind: kind, detail: error.localizedDescription, offersHttp: proceed != nil)
        let html = errorPageHtml(text: text, address: failingURL, proceedLink: proceed, dark: isDark)
        page.showHTML(html, for: failingURL)
    }

    func openOutside(_ url: URL) {
        UIApplication.shared.open(url, options: [:]) { [weak self] opened in
            if !opened { Task { @MainActor in self?.toast(t("ios_open_failed")) } }
        }
    }

    func proceedOverHttp(_ page: PageController, link: String) -> Bool {
        guard https.isProceedLink(link: link) else { return false }
        if let target = https.acceptHttp(tab: page.tabID, link: link), live(page) { load(page, target) }
        return true
    }

    func createWindow(from page: PageController, configuration: WKWebViewConfiguration) -> PageController? {
        guard live(page), let id = openTab("", inPrivate: page.isPrivate, background: false) else { return nil }
        let created = makePage(id: id, isPrivate: page.isPrivate, configuration: configuration)
        // The window's configuration shares the opener's content controller, rules included.
        created.blockingApplied = page.blockingApplied
        created.rulesRevision = page.rulesRevision
        // Until the opener fills the window the tab counts as loading, so its start page does not show.
        browser.committed(id: id, address: "about:blank", title: "", loading: true, back: false, forward: false)
        refresh()
        return created
    }

    func closeWindow(_ page: PageController) {
        Task { if live(page) { closeTab(page.tabID) } }
    }

    func mediaCapture(
        _ page: PageController, origin: WKSecurityOrigin, type: WKMediaCaptureType,
        decide: @escaping (WKPermissionDecision) -> Void
    ) {
        let permissions: [MobilePermission]
        switch type {
        case .camera: permissions = [.camera]
        case .microphone: permissions = [.microphone]
        default: permissions = [.camera, .microphone]
        }
        let port = origin.port > 0 ? ":\(origin.port)" : ""
        let address = "\(origin.protocol)://\(origin.host)\(port)/"
        let states = permissions.map { library.permissionState(address: address, permission: $0, private: page.isPrivate) }
        if states.contains(.block) {
            decide(.deny)
        } else if states.allSatisfy({ $0 == .allow }) {
            decide(.grant)
        } else {
            enqueue(PermissionAsk(pageID: page.tabID, host: origin.host, permissions: permissions, canRemember: !page.isPrivate) { [weak self] allow, remember in
                guard let self else { return decide(.deny) }
                if remember {
                    for permission in permissions {
                        library.setPermissionState(address: address, permission: permission, state: allow ? .allow : .block)
                    }
                    libraryChanged()
                }
                decide(allow ? .grant : .deny)
            })
        }
    }

    func downloadBegan(_ page: PageController, download: WKDownload) {
        download.delegate = downloads
    }

    func longPress(_ page: PageController, target: LinkTarget) {
        if live(page), state.active?.id == page.tabID { linkTarget = target }
    }

    func contentProcessEnded(_ page: PageController) {
        guard live(page) else { return }
        // WebKit lets the page be asked for again; the tab keeps its place. iOS ends the processes of tabs in the
        // background when memory is short, so only the tab in front is loaded at once and the others when they come
        // forward (loading them all would ask for the memory again).
        if state.active?.id == page.tabID {
            reload(page)
        } else {
            page.needsReload = true
        }
    }
}
