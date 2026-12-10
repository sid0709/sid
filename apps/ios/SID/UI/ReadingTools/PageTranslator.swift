import Foundation
import NaturalLanguage
import Translation

/// One translation of one page: from what language to what.
struct TranslationJob: Equatable {
    let id = UUID()
    let tab: UInt64
    let source: Locale.Language
    let target: Locale.Language
}

/// Where each tab stands with translation. The work itself is done by `ReadingTools` (with the system's Translation framework,
/// iOS 18 and later); this keeps what the banner over the page shows.
@MainActor
final class PageTranslator: ObservableObject {
    enum Phase: Equatable {
        case idle
        /// The page is in another language than the person's: the banner asks.
        case offer(source: Locale.Language)
        case working
        case done(source: Locale.Language)
    }

    @Published private(set) var phases: [UInt64: Phase] = [:]
    /// The translation to run now; the host view of the Translation framework picks it up.
    @Published private(set) var job: TranslationJob?
    /// The languages pages can be translated into, as the system lists them (iOS 18 and later), by name. Empty until
    /// `loadLanguages` has asked.
    @Published private(set) var languages: [Locale.Language] = []

    private static let neverKey = "sid.translate.never"

    func phase(of tab: UInt64) -> Phase { phases[tab] ?? .idle }

    func setPhase(_ phase: Phase, for tab: UInt64) {
        if phase == .idle { phases.removeValue(forKey: tab) } else { phases[tab] = phase }
    }

    /// A page began to load in the tab, or the tab closed: what was shown about it is over.
    func pageStarted(_ tab: UInt64) {
        phases.removeValue(forKey: tab)
        if job?.tab == tab { job = nil }
    }

    func begin(_ job: TranslationJob) {
        phases[job.tab] = .working
        self.job = job
    }

    func finished(_ job: TranslationJob, ok: Bool) {
        if self.job == job { self.job = nil }
        if ok {
            phases[job.tab] = .done(source: job.source)
        } else {
            phases.removeValue(forKey: job.tab)
        }
    }

    // MARK: Languages

    /// The language of the person's device.
    static var deviceLanguage: Locale.Language { Locale.current.language }

    /// The language pages are translated into: the one the person picked, else the device's.
    static var target: Locale.Language {
        let picked = TranslatePrefs.shared.target
        return picked.isEmpty ? deviceLanguage : Locale.Language(identifier: picked)
    }

    /// Asks the system once which languages it translates, and keeps them by name. Returns them.
    @discardableResult
    func loadLanguages() async -> [Locale.Language] {
        guard languages.isEmpty else { return languages }
        guard #available(iOS 18, *) else { return [] }
        let found = await LanguageAvailability().supportedLanguages
        var seen = Set<String>()
        let unique = found.filter { seen.insert($0.maximalIdentifier).inserted }
        languages = unique.sorted { Self.name(of: $0).localizedCompare(Self.name(of: $1)) == .orderedAscending }
        return languages
    }

    /// `language` as the Translation framework names it: of the languages it supports, the one with the same code (and
    /// script, where it has one), of the same region when there are several. A device set to English with the region
    /// Korea is "en-KR", which the framework does not know; it knows "en-US". The language with its code (and script)
    /// alone when nothing matches or the list is not known.
    static func fitted(_ language: Locale.Language, among supported: [Locale.Language]) -> Locale.Language {
        guard let code = language.languageCode else { return language }
        let same = supported.filter { candidate in
            candidate.languageCode == code
                && (language.script == nil || candidate.script == nil || candidate.script == language.script)
        }
        if let exact = same.first(where: { $0.region != nil && $0.region == language.region }) { return exact }
        return same.first ?? Locale.Language(languageCode: code, script: language.script)
    }

    /// The language of the text: what the recognizer finds, else what the page says of itself.
    static func detect(text: String, declared: String) -> Locale.Language? {
        let recognizer = NLLanguageRecognizer()
        recognizer.processString(text)
        if let code = recognizer.dominantLanguage?.rawValue, code != "und" { return Locale.Language(identifier: code) }
        return declared.isEmpty ? nil : Locale.Language(identifier: declared)
    }

    static func sameLanguage(_ a: Locale.Language, _ b: Locale.Language) -> Bool {
        guard let first = a.languageCode, let second = b.languageCode else { return false }
        return first == second
    }

    /// The name of a language in the person's own language ("English", "영어").
    static func name(of language: Locale.Language) -> String {
        let code = language.minimalIdentifier
        return Locale.current.localizedString(forIdentifier: code) ?? code
    }

    /// The name of a language in that language itself ("한국어" for Korean).
    static func ownName(of language: Locale.Language) -> String {
        let code = language.minimalIdentifier
        return Locale(identifier: code).localizedString(forIdentifier: code) ?? code
    }

    // MARK: Sites that never get an offer

    func neverOffers(host: String) -> Bool {
        (UserDefaults.standard.stringArray(forKey: Self.neverKey) ?? []).contains(host)
    }

    func neverOffer(host: String) {
        var hosts = UserDefaults.standard.stringArray(forKey: Self.neverKey) ?? []
        if !hosts.contains(host) { hosts.append(host) }
        UserDefaults.standard.set(hosts, forKey: Self.neverKey)
    }

    func forgetNeverOffers() {
        UserDefaults.standard.removeObject(forKey: Self.neverKey)
    }

    var neverOfferCount: Int { (UserDefaults.standard.stringArray(forKey: Self.neverKey) ?? []).count }
}

/// The person's choice about being offered a translation.
final class TranslatePrefs: ObservableObject {
    static let shared = TranslatePrefs()

    /// A page in another language than the device's is offered for translation (iOS 18 and later).
    @Published var offer: Bool {
        didSet { UserDefaults.standard.set(offer, forKey: "sid.translate.offer") }
    }

    /// The language pages are translated into (its full identifier, as `Locale.Language.maximalIdentifier` gives it);
    /// empty for the device's language.
    @Published var target: String {
        didSet { UserDefaults.standard.set(target, forKey: "sid.translate.target") }
    }

    private init() {
        offer = UserDefaults.standard.object(forKey: "sid.translate.offer") as? Bool ?? true
        target = UserDefaults.standard.string(forKey: "sid.translate.target") ?? ""
    }
}
