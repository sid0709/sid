package org.sid.browser.ui.settings

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.HorizontalDivider
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import org.sid.browser.BrowserStore
import org.sid.browser.R
import uniffi.sid_mobile.searchEngines

/** Search engine and search suggestions. */
@Composable
internal fun SearchSection(store: BrowserStore) {
    val settings = remember(store.settingsVersion) { store.library.settings() }
    val engines = remember { searchEngines() }
    Column {
        SettingsHeading(stringResource(R.string.settings_search_engine_heading))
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
        HorizontalDivider(Modifier.padding(vertical = 8.dp))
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
