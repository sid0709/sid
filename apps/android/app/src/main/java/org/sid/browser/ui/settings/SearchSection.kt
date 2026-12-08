package org.sid.browser.ui.settings

import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.res.stringResource
import org.sid.browser.BrowserStore
import org.sid.browser.R
import uniffi.sid_mobile.searchEngines

/** Search engine and search suggestions. */
@Composable
internal fun SearchSection(store: BrowserStore) {
    val settings = remember(store.settingsVersion) { store.library.settings() }
    val engines = remember { searchEngines() }
    SettingsGroup(stringResource(R.string.settings_search_engine_heading)) {
        SettingsCard {
            engines.forEach { engine ->
                SettingsRadioRow(
                    title = engine.name,
                    summary = null,
                    selected = engine.key == settings.searchEngine,
                    onSelect = {
                        store.applySettings(store.library.settings().copy(searchEngine = engine.key))
                    },
                )
            }
        }
    }
    SettingsGroup {
        SettingsCard {
            SettingsSwitchRow(
                title = stringResource(R.string.settings_search_suggestions),
                summary = stringResource(R.string.settings_search_suggestions_summary),
                checked = settings.searchSuggestions,
                onCheckedChange = { on ->
                    store.applySettings(store.library.settings().copy(searchSuggestions = on))
                },
            )
        }
    }
}
