import SwiftUI
import WebKit

/// The reading tools of the page in front: find with a count, reader view, read aloud and translation. The store owns one
/// (`BrowserStore.reading`); the views of the tools are in this folder. The tools are page scripts that are sent to a page
/// when the person asks (no page carries them before), so they cost nothing while they are not used.
@MainActor
final class ReadingTools: ObservableObject {
    unowned let store: BrowserStore
    let readerPrefs = ReaderPrefs.shared
    let speaker = ReadAloud()
    let translator = PageTranslator()

    /// The tabs that show their page in reader view.
    @Published private(set) var readerTabs: Set<UInt64> = []
    /// The panel with the looks of reader view is open.
    @Published var readerPanelOpen = false
    /// The tab that the player of read aloud belongs to.
    @Published private(set) var speakingTab: UInt64?
    /// The choice of the language to translate into is up; `languageNote` says why when it opened on its own (the page
    /// was already in the language chosen before).
    @Published var choosingLanguage = false
    var languageNote: String?

    private var findTask: Task<Void, Never>?

    init(store: BrowserStore) {
        self.store = store
        speaker.onPart = { [weak self] index in self?.highlight(index) }
        speaker.onStopped = { [weak self] in self?.speechEnded() }
    }

    /// A page script posted to one of this feature's channels. True when it was one of them. The reading tools have none: they
    /// call into the page and read what it returns.
    func receive(_ message: WKScriptMessage, from page: PageController) -> Bool {
        false
    }

    // MARK: Find in page

    func openFind() {
        guard store.activePage != nil else { return }
        store.find = FindState()
    }

    /// The words typed, or (the same words again) a step to the next match, or the previous one when `backwards`. The page
    /// counts the matches and says which one the person is at; a page that cannot count is searched by WebKit's own find.
    func findQuery(_ text: String, backwards: Bool = false) {
        guard let page = store.activePage else { return }
        let before = store.find
        let stepping = !text.isEmpty && before?.query == text
        store.find = FindState(
            query: text, matched: stepping ? (before?.matched ?? true) : true, index: stepping ? (before?.index ?? 0) : 0,
            total: stepping ? (before?.total ?? 0) : 0, capped: stepping ? (before?.capped ?? false) : false)
        findTask?.cancel()
        guard !text.isEmpty else {
            page.clearFind()
            Task { await page.call(FindScript.source + FindScript.clear) }
            return
        }
        findTask = Task {
            // Typing waits a moment, so that a quick hand does not search for every letter.
            if !stepping {
                try? await Task.sleep(nanoseconds: 140_000_000)
                if Task.isCancelled { return }
            }
            let result = await page.call(FindScript.source + FindScript.find, ["query": text, "back": backwards]) as? [String: Any]
            if Task.isCancelled || store.find?.query != text { return }
            if let result, result["supported"] as? Bool == true {
                let total = (result["total"] as? NSNumber)?.intValue ?? 0
                let index = (result["index"] as? NSNumber)?.intValue ?? 0
                store.find = FindState(
                    query: text, matched: total > 0, index: index, total: total, capped: result["capped"] as? Bool ?? false)
            } else {
                let matched = await page.find(text, backwards: backwards)
                if Task.isCancelled || store.find?.query != text { return }
                store.find = FindState(query: text, matched: matched)
            }
        }
    }

    func closeFindBar() {
        guard store.find != nil else { return }
        findTask?.cancel()
        store.find = nil
        guard let page = store.activePage else { return }
        page.clearFind()
        Task { await page.call(FindScript.source + FindScript.clear) }
    }

    // MARK: What the pages report

    /// A page began to load: what the tools did to the old one is over.
    func pageStarted(_ page: PageController) {
        if readerTabs.contains(page.tabID) { readerTabs.remove(page.tabID) }
        if speakingTab == page.tabID { speaker.stop() }
        translator.pageStarted(page.tabID)
    }

    /// A tab closed.
    func tabClosed(_ id: UInt64) {
        readerTabs.remove(id)
        if speakingTab == id { speaker.stop() }
        translator.pageStarted(id)
    }

    func setReader(_ on: Bool, for id: UInt64) {
        if on { readerTabs.insert(id) } else { readerTabs.remove(id) }
    }

    func setSpeakingTab(_ id: UInt64?) {
        speakingTab = id
    }
}

/// The scripts of the reading tools (`ScriptRegistry` installs them on every web view): none, the tools are sent when asked.
enum ReadingToolsScripts {
    static var all: [PageScript] { [] }
}
