package org.sid.browser.ui.settings

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.HorizontalDivider
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import org.sid.browser.BrowserStore
import org.sid.browser.R

/**
 * HTTPS first, third-party cookies, and the two ways on: site permissions (another section) and
 * clearing browsing data (a dialog). `showMessage` tells the person what happened.
 */
@Composable
internal fun PrivacySection(
    store: BrowserStore,
    onOpenPermissions: () -> Unit,
    showMessage: (String) -> Unit,
) {
    val settings = remember(store.settingsVersion) { store.library.settings() }
    var clearing by rememberSaveable { mutableStateOf(false) }
    val clearedMessage = stringResource(R.string.settings_clear_done)
    Column {
        SettingsSwitchRow(
            title = stringResource(R.string.settings_https_first),
            summary = stringResource(R.string.settings_https_first_summary),
            checked = settings.httpsOnly,
            onCheckedChange = { on ->
                store.applySettings(store.library.settings().copy(httpsOnly = on))
            },
        )
        SettingsSwitchRow(
            title = stringResource(R.string.settings_block_third_party_cookies),
            summary = stringResource(R.string.settings_block_third_party_cookies_summary),
            checked = settings.blockThirdPartyCookies,
            onCheckedChange = { on ->
                store.applySettings(store.library.settings().copy(blockThirdPartyCookies = on))
            },
        )
        HorizontalDivider(Modifier.padding(vertical = 8.dp))
        SettingsEntryRow(
            title = stringResource(R.string.settings_section_permissions),
            summary = stringResource(R.string.settings_site_permissions_entry_summary),
            onClick = onOpenPermissions,
        )
        SettingsEntryRow(
            title = stringResource(R.string.settings_clear_data_entry),
            summary = stringResource(R.string.settings_clear_data_entry_summary),
            onClick = { clearing = true },
        )
    }
    if (clearing) {
        ClearDataDialog(
            onDismiss = { clearing = false },
            onClear = { history, siteData, cache ->
                clearing = false
                store.clearBrowsingData(history = history, siteData = siteData, cache = cache)
                showMessage(clearedMessage)
            },
        )
    }
}
