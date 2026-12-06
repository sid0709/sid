import SwiftUI

/// Search engine and search suggestions.
struct SearchSettingsPage: View {
    @EnvironmentObject private var store: BrowserStore
    private let engines = searchEngines()

    var body: some View {
        List {
            Section(t("settings_search_engine_heading")) {
                ForEach(engines, id: \.key) { engine in
                    SettingsRadioRow(title: engine.name, selected: engine.key == store.settings.searchEngine) {
                        store.changeSettings { $0.searchEngine = engine.key }
                    }
                }
            }
            Section {
                SettingsToggleRow(
                    title: t("settings_search_suggestions"),
                    summary: t("settings_search_suggestions_summary"),
                    isOn: store.settingBinding(\.searchSuggestions)
                )
            }
        }
    }
}
