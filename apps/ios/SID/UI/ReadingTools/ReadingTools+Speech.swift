import Foundation

/// Read aloud: the paragraphs of the page in front, spoken by the system's voice (`ReadAloud`), with the paragraph being
/// read marked on the page. The page script (`ReaderScript`) lists the paragraphs, from reader view when it is on, else from
/// the article of the page.
extension ReadingTools {
    func startReadAloud() {
        guard let page = store.activePage, isWebPage(address: page.webView.url?.absoluteString ?? "") else { return }
        speaker.stop()
        Task {
            let result = await page.call(ReaderScript.source + ReaderScript.listen) as? [String: Any]
            guard result?["ok"] as? Bool == true, let parts = result?["parts"] as? [String], !parts.isEmpty else {
                store.toast(t("ios_ra_unavailable"))
                return
            }
            setSpeakingTab(page.tabID)
            speaker.start(parts: parts)
        }
    }

    /// The reader moved to a paragraph: the page marks it and scrolls to it.
    func highlight(_ index: Int) {
        guard let tab = speakingTab, let page = store.pages[tab] else { return }
        Task { await page.call(ReaderScript.source + ReaderScript.highlight, ["index": index]) }
    }

    /// Reading ended (the end of the page, or stopped): the mark goes.
    func speechEnded() {
        if let tab = speakingTab, let page = store.pages[tab] {
            Task { await page.call(ReaderScript.source + ReaderScript.highlight, ["index": -1]) }
        }
        setSpeakingTab(nil)
    }
}
