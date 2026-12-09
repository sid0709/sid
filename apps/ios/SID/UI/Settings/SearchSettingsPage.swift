import SwiftUI

/// Search engine and search suggestions.
struct SearchSettingsPage: View {
    @EnvironmentObject private var store: BrowserStore
    private let engines = searchEngines()

    var body: some View {
        let settings = store.settings
        SettingsGroup(title: t("settings_search_engine_heading")) {
            SettingsCard {
                ForEach(engines, id: \.key) { engine in
                    SettingsRadioRow(title: engine.name, selected: engine.key == settings.searchEngine) {
                        store.changeSettings { $0.searchEngine = engine.key }
                    }
                }
            }
        }
        SettingsGroup {
            SettingsCard {
                SettingsSwitchRow(
                    title: t("settings_search_suggestions"),
                    summary: t("settings_search_suggestions_summary"),
                    checked: settings.searchSuggestions
                ) { on in
                    store.changeSettings { $0.searchSuggestions = on }
                }
            }
        }
    }
}
