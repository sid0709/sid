package org.sid.browser.ui.settings

import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import org.sid.browser.R

/**
 * What to clear is chosen here, on the design's confirm sheet; all three are on at first. Nothing is cleared until
 * Clear. The sheet leaves with its own motion once `visible` turns false.
 */
@Composable
internal fun ClearDataDialog(
    visible: Boolean,
    onDismiss: () -> Unit,
    onClear: (history: Boolean, siteData: Boolean, cache: Boolean) -> Unit,
) {
    SettingsSheet(visible = visible, onDismiss = onDismiss) {
        var history by remember { mutableStateOf(true) }
        var siteData by remember { mutableStateOf(true) }
        var cache by remember { mutableStateOf(true) }
        SettingsSheetText(
            title = stringResource(R.string.settings_clear_dialog_title),
            message = stringResource(R.string.settings_clear_dialog_warning),
        )
        SettingsCard(Modifier.padding(top = 10.dp), inSheet = true) {
            SettingsSwitchRow(stringResource(R.string.settings_clear_history), null, history, { history = it })
            SettingsSwitchRow(stringResource(R.string.settings_clear_site_data), null, siteData, { siteData = it })
            SettingsSwitchRow(stringResource(R.string.settings_clear_cache), null, cache, { cache = it })
        }
        SettingsSheetButtons(
            confirm = stringResource(R.string.common_clear),
            onConfirm = { onClear(history, siteData, cache) },
            onSecondary = onDismiss,
            danger = true,
            confirmEnabled = history || siteData || cache,
        )
    }
}
