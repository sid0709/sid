import SwiftUI

/// The rows the page menu gets for the tools: print, save as PDF, a screenshot of the whole page.
struct PageToolsMenuGroup: View {
    let onPage: Bool
    @EnvironmentObject private var store: BrowserStore
    @Environment(\.sheetDismiss) private var dismiss

    var body: some View {
        if onPage {
            SheetList {
                SheetRow(t("ios_pt_print"), icon: "print") { dismiss(then: { store.tools.printPage() }) }
                SheetRow(t("ios_pt_save_pdf"), icon: "file") { dismiss(then: { store.tools.savePDF() }) }
                SheetRow(t("ios_pt_full_screenshot"), icon: "camera") { dismiss(then: { store.tools.fullPageScreenshot() }) }
            }
            .padding(.top, 12)
        }
    }
}

/// What the tools draw over the page, between the bars: a pill of glass that says what is being made.
struct PageToolsLayer: View {
    @EnvironmentObject private var store: BrowserStore

    var body: some View {
        PageToolsPill(tools: store.tools)
    }
}

private struct PageToolsPill: View {
    @ObservedObject var tools: PageTools

    var body: some View {
        SidGlassGroup {
            ZStack {
                if let job = tools.job {
                    pill(job)
                        .sidGlassMaterialize()
                        .transition(.scale(scale: 0.86, anchor: .top).combined(with: .opacity))
                }
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        .padding(.top, 10)
        .padding(.horizontal, 16)
        .allowsHitTesting(false)
        .animation(.sidGlass, value: tools.job != nil)
    }

    private func pill(_ job: PageToolJob) -> some View {
        SidGlassPill {
            if let progress = job.progress {
                SidProgressRing(progress: progress)
            } else {
                SheetSpinner(size: 18)
            }
            SheetText(job.text, size: 14, weight: 620, maxLines: 1)
        }
        .accessibilityElement(children: .combine)
    }
}

/// The group of Settings the page tools add: what to hide, what to warn about, what to preview.
struct PageToolsSettingsGroup: View {
    @ObservedObject private var prefs = PageToolsPrefs.shared

    var body: some View {
        SettingsGroup(title: t("ios_pt_settings_heading")) {
            SettingsCard {
                SettingsSwitchRow(
                    title: t("ios_pt_cookies_title"), summary: t("ios_pt_cookies_summary"), checked: prefs.hideCookieBanners
                ) { prefs.hideCookieBanners = $0 }
                SettingsSwitchRow(
                    title: t("ios_pt_dangerous_title"), summary: t("ios_pt_dangerous_summary"), checked: prefs.warnDangerousSites
                ) { prefs.warnDangerousSites = $0 }
                SettingsSwitchRow(
                    title: t("ios_pt_preview_title"), summary: t("ios_pt_preview_summary"), checked: prefs.previewLinks
                ) { prefs.previewLinks = $0 }
            }
        }
    }
}
