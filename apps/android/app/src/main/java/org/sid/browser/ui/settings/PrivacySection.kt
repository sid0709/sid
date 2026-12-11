package org.sid.browser.ui.settings

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.res.stringResource
import org.sid.browser.BrowserStore
import org.sid.browser.R

/**
 * HTTPS first, third-party cookies, and the two ways on: site permissions (another section) and
 * clearing browsing data (a sheet). `showMessage` tells the person what happened.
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
    SettingsGroup {
        SettingsCard {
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
        }
    }
    SettingsGroup {
        SettingsCard {
            SettingsEntryRow(
                title = stringResource(R.string.settings_section_permissions),
                summary = stringResource(R.string.settings_site_permissions_entry_summary),
                onClick = onOpenPermissions,
            )
        }
    }
    SettingsGroup {
        SettingsButton(
            text = stringResource(R.string.settings_clear_data_entry),
            onClick = { clearing = true },
            look = ButtonLook.Danger,
            icon = "trash",
        )
        SettingsNote(stringResource(R.string.settings_clear_data_entry_summary))
    }
    ClearDataDialog(
        visible = clearing,
        onDismiss = { clearing = false },
        onClear = { history, siteData, cache ->
            clearing = false
            store.clearBrowsingData(history = history, siteData = siteData, cache = cache)
            showMessage(clearedMessage)
        },
    )
}
