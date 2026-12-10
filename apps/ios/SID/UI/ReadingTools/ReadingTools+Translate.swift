import SwiftUI
import Translation

/// Translation of the page in front, with the system's Translation framework (iOS 18 and later): the translations are made on
/// the device, and the first time for a language the system asks to download it. Before iOS 18 the rows are not offered.
extension ReadingTools {
    /// Whether this system can translate pages.
    static var canTranslate: Bool {
        if #available(iOS 18, *) { return true }
        return false
    }

    /// Opens the choice of the language to translate the page in front into (the menu row, and the banner's menu).
    func chooseLanguage(note: String? = nil) {
        languageNote = note
        choosingLanguage = true
    }

    /// Translates the page in front into `language`, which is kept for the next pages, or into the language chosen
    /// before (the device's, unless one was picked): the banner's button. A page that is in that language already opens
    /// the choice of languages, so that another can be picked.
    func translatePage(into language: Locale.Language? = nil) {
        guard let page = store.activePage, isWebPage(address: page.webView.url?.absoluteString ?? "") else { return }
        if let language { TranslatePrefs.shared.target = language.maximalIdentifier }
        Task {
            let sample = await page.call(TranslateScript.source + TranslateScript.sample) as? [String: Any]
            let text = sample?["text"] as? String ?? ""
            let declared = sample?["lang"] as? String ?? ""
            guard let detected = PageTranslator.detect(text: text, declared: declared) else {
                store.toast(t("ios_tr_unknown"))
                return
            }
            let supported = await translator.loadLanguages()
            let source = PageTranslator.fitted(detected, among: supported)
            let target = PageTranslator.fitted(PageTranslator.target, among: supported)
            if PageTranslator.sameLanguage(source, target) {
                let same = t("ios_tr_same", PageTranslator.name(of: target))
                // Picked just now from the list: say so. From the banner: offer the list, to pick another.
                if language == nil { chooseLanguage(note: same) } else { store.toast(same) }
                return
            }
            if #available(iOS 18, *), await LanguageAvailability().status(from: source, to: target) == .unsupported {
                store.toast(t("ios_tr_unavailable", PageTranslator.name(of: source), PageTranslator.name(of: target)))
                return
            }
            translator.begin(TranslationJob(tab: page.tabID, source: source, target: target))
        }
    }

    /// Puts the page's own words back.
    func showOriginal() {
        guard let page = store.activePage else { return }
        translator.setPhase(.idle, for: page.tabID)
        Task { await page.call(TranslateScript.source + TranslateScript.restore) }
    }

    /// Hides the offer for the tab; with `never` the site is not offered again.
    func dismissOffer(never: Bool = false) {
        guard let page = store.activePage else { return }
        if never, let host = page.webView.url?.host { translator.neverOffer(host: host) }
        translator.setPhase(.idle, for: page.tabID)
    }

    /// A page finished loading: when it says it is in another language than the one pages are translated into, and the
    /// pair is available, the banner offers to translate it.
    func pageFinished(_ page: PageController) {
        guard #available(iOS 18, *), TranslatePrefs.shared.offer, store.activePage === page,
              let address = page.webView.url?.absoluteString, isWebPage(address: address), page.errorAddress == nil,
              let host = page.webView.url?.host, !translator.neverOffers(host: host) else { return }
        Task {
            let declared = await page.call("return document.documentElement.lang || ''") as? String ?? ""
            guard !declared.isEmpty else { return }
            let supported = await translator.loadLanguages()
            let source = PageTranslator.fitted(Locale.Language(identifier: declared), among: supported)
            let target = PageTranslator.fitted(PageTranslator.target, among: supported)
            guard !PageTranslator.sameLanguage(source, target) else { return }
            let status = await LanguageAvailability().status(from: source, to: target)
            guard status != .unsupported, store.activePage === page, translator.phase(of: page.tabID) == .idle else { return }
            translator.setPhase(.offer(source: source), for: page.tabID)
        }
    }

    /// Runs the translation `job` with the session the Translation framework gives: the pieces of the page go to it in batches
    /// and what comes back is put in their places, from the top of the screen down.
    @available(iOS 18.0, *)
    func runTranslation(_ session: TranslationSession, job: TranslationJob) async {
        guard let page = store.pages[job.tab] else {
            translator.finished(job, ok: false)
            return
        }
        var ok = true
        var translated = 0
        for _ in 0 ..< 40 {
            guard let batch = await page.call(TranslateScript.source + TranslateScript.collect, ["limit": 80]) as? [String: Any],
                  let items = batch["items"] as? [[String: Any]], !items.isEmpty else { break }
            let requests = items.compactMap { item -> TranslationSession.Request? in
                guard let place = (item["i"] as? NSNumber)?.intValue, let text = item["t"] as? String else { return nil }
                return TranslationSession.Request(sourceText: text, clientIdentifier: String(place))
            }
            do {
                let responses = try await session.translations(from: requests)
                let results: [[String: Any]] = responses.compactMap { response in
                    guard let id = response.clientIdentifier, let place = Int(id) else { return nil }
                    return ["i": place, "t": response.targetText]
                }
                translated += results.count
                await page.call(TranslateScript.source + TranslateScript.apply, ["items": results])
            } catch {
                ok = false
                break
            }
            if (batch["left"] as? NSNumber)?.intValue == 0 { break }
        }
        if !ok && translated == 0 { store.toast(t("ios_tr_failed")) }
        translator.finished(job, ok: ok || translated > 0)
    }
}
