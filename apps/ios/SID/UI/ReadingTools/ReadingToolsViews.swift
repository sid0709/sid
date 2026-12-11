import SwiftUI
import Translation

/// The rows the page menu gets for reading: reader view, read aloud, translate.
struct ReadingToolsMenuGroup: View {
    let onPage: Bool
    @EnvironmentObject private var store: BrowserStore

    var body: some View {
        if onPage {
            ReadingMenuRows(reading: store.reading, translator: store.reading.translator, speaker: store.reading.speaker)
        }
    }
}

private struct ReadingMenuRows: View {
    @EnvironmentObject private var store: BrowserStore
    @Environment(\.sheetDismiss) private var dismiss
    @ObservedObject var reading: ReadingTools
    @ObservedObject var translator: PageTranslator
    @ObservedObject var speaker: ReadAloud

    var body: some View {
        let tab = store.state.active?.id
        let reader = tab.map { reading.readerTabs.contains($0) } ?? false
        let speaking = speaker.state != .idle && reading.speakingTab == tab
        let translated = tab.map { id -> Bool in
            if case .done = translator.phase(of: id) { return true }
            return false
        } ?? false
        SheetList {
            SheetRow(t(reader ? "ios_rd_exit" : "ios_rd_enter"), icon: "reader") {
                dismiss(then: { reading.toggleReader() })
            }
            SheetRow(t(speaking ? "ios_ra_stop" : "ios_ra_start"), icon: "volume") {
                dismiss(then: { speaking ? speaker.stop() : reading.startReadAloud() })
            }
            if ReadingTools.canTranslate {
                SheetRow(t(translated ? "ios_tr_show_original" : "ios_tr_translate"), icon: "translate") {
                    dismiss(then: { translated ? reading.showOriginal() : reading.chooseLanguage() })
                }
            }
        }
        .padding(.top, 12)
    }
}

/// What the reading tools draw over the page, between the bars: the bar of reader view with its panel, the player of read
/// aloud, and the banner of translation.
struct ReadingToolsLayer: View {
    @EnvironmentObject private var store: BrowserStore

    var body: some View {
        ReadingOverlay(reading: store.reading, translator: store.reading.translator, speaker: store.reading.speaker, tools: store.tools)
    }
}

private struct ReadingOverlay: View {
    @EnvironmentObject private var store: BrowserStore
    @ObservedObject var reading: ReadingTools
    @ObservedObject var translator: PageTranslator
    @ObservedObject var speaker: ReadAloud
    @ObservedObject var tools: PageTools

    var body: some View {
        let tab = store.state.active?.id
        let reader = tab.map { reading.readerTabs.contains($0) } ?? false
        let speakingAny = speaker.state != .idle
        let speakingHere = speakingAny && reading.speakingTab == tab
        ZStack {
            VStack(spacing: 0) {
                if let tab {
                    TranslateBanner(translator: translator, reading: reading, tab: tab)
                        .padding(.top, tools.job == nil ? 10 : 64)
                }
                Spacer(minLength: 0)
            }
            .padding(.horizontal, 16)
            VStack(spacing: 10) {
                Spacer(minLength: 0)
                if reader, reading.readerPanelOpen { ReaderPanel(reading: reading, prefs: reading.readerPrefs) }
                // Reading goes on when another tab comes forward, so the player stays.
                if speakingAny { ReadAloudPlayer(speaker: speaker) }
                if reader { ReaderBar(reading: reading, speaker: speaker, speaking: speakingHere) }
            }
            .padding(.horizontal, 16)
            .padding(.bottom, store.toastText == nil ? 12 : 74)
            .animation(.sidGlass, value: reader)
            .animation(.sidGlass, value: speakingAny)
            .animation(.sidGlass, value: reading.readerPanelOpen)
            .animation(.sidGlassQuick, value: store.toastText == nil)
            translationHost
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .sheet(isPresented: $reading.choosingLanguage) {
            TranslateLanguageSheet(translator: translator, note: reading.languageNote) { reading.translatePage(into: $0) }
        }
        // A tab that is not in front takes its panel with it.
        .onChange(of: tab) { _, _ in reading.readerPanelOpen = false }
    }

    @ViewBuilder
    private var translationHost: some View {
        if #available(iOS 18, *) {
            TranslationHost(reading: reading, translator: translator)
        }
    }
}

/// Holds the session of the Translation framework while a translation runs. It draws next to nothing (a point, so that the
/// framework has a view in the window to ask from, the first time a language is downloaded); the framework gives the
/// session to the view, and `ReadingTools.runTranslation` does the work with it. The configuration is kept between
/// translations: a new pair of languages replaces it, the same pair again is invalidated, either of which starts the task.
@available(iOS 18.0, *)
private struct TranslationHost: View {
    let reading: ReadingTools
    @ObservedObject var translator: PageTranslator
    @State private var configuration: TranslationSession.Configuration?
    @State private var job: TranslationJob?

    var body: some View {
        Color.clear
            .frame(width: 1, height: 1)
            .allowsHitTesting(false)
            .accessibilityHidden(true)
            .translationTask(configuration) { session in
                guard let running = job else { return }
                await reading.runTranslation(session, job: running)
                if job == running { job = nil }
            }
            .onChange(of: translator.job) { _, next in
                guard let next else { return }
                job = next
                if configuration?.source == next.source && configuration?.target == next.target {
                    configuration?.invalidate()
                } else {
                    configuration = TranslationSession.Configuration(source: next.source, target: next.target)
                }
            }
    }
}

/// The groups of Settings the reading tools add: how reader view looks, and whether pages are offered for translation.
struct ReadingToolsSettingsGroup: View {
    @EnvironmentObject private var store: BrowserStore
    @ObservedObject private var reader = ReaderPrefs.shared
    @ObservedObject private var translate = TranslatePrefs.shared

    private var themes: [(value: ReaderTheme, label: String)] {
        [(.auto, t("ios_rd_theme_auto")), (.light, t("ios_rd_theme_light")), (.sepia, t("ios_rd_theme_sepia")), (.dark, t("ios_rd_theme_dark"))]
    }

    private var fonts: [(value: ReaderFont, label: String)] {
        [(.sans, t("ios_rd_font_sans")), (.serif, t("ios_rd_font_serif"))]
    }

    var body: some View {
        SettingsGroup(title: t("ios_rd_settings_heading")) {
            SettingsCard {
                SettingsStaticRow(minHeight: 60) {
                    VStack(alignment: .leading, spacing: 10) {
                        SettingsText(t("ios_rd_theme"), size: 15.5)
                        SettingsSegmented(options: themes, selected: reader.theme) { reader.theme = $0 }
                    }
                }
                SettingsStaticRow(minHeight: 60) {
                    VStack(alignment: .leading, spacing: 10) {
                        SettingsText(t("ios_rd_font"), size: 15.5)
                        SettingsSegmented(options: fonts, selected: reader.font) { reader.font = $0 }
                    }
                }
                SettingsStaticRow(minHeight: 58) {
                    SettingsText(t("ios_rd_size"), size: 15.5).frame(maxWidth: .infinity, alignment: .leading)
                    SettingsStepper(
                        value: "\(ReaderPrefs.sizes[reader.sizeStep])",
                        smallerLabel: t("settings_ui_step_smaller"), smallerDescription: t("settings_ui_text_smaller"),
                        onSmaller: reader.canShrink ? { reader.sizeStep -= 1 } : nil,
                        largerLabel: t("settings_ui_step_larger"), largerDescription: t("settings_ui_text_larger"),
                        onLarger: reader.canGrow ? { reader.sizeStep += 1 } : nil)
                }
                if ReadingTools.canTranslate {
                    TranslateTargetRow(translator: store.reading.translator)
                    SettingsSwitchRow(
                        title: t("ios_tr_offer_title"), summary: t("ios_tr_offer_summary"), checked: translate.offer
                    ) { translate.offer = $0 }
                    NeverOfferRow(translator: store.reading.translator)
                }
            }
        }
    }
}

/// "Sites that are not offered": a row with a button that forgets them, shown while there are some.
private struct NeverOfferRow: View {
    @ObservedObject var translator: PageTranslator
    @State private var forgotten = false

    var body: some View {
        if translator.neverOfferCount > 0 && !forgotten {
            SettingsRow(
                title: t("ios_tr_never_title"), summary: t("ios_tr_never_summary", translator.neverOfferCount)
            ) {
                translator.forgetNeverOffers()
                forgotten = true
            }
        }
    }
}
