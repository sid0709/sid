package org.sid.browser.ui.settings

import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import java.text.DateFormat
import java.util.Date
import org.sid.browser.BrowserStore
import org.sid.browser.R
import uniffi.sid_mobile.filterLists

/** The date and time of a moment given in seconds since 1970, in the person's locale. */
private fun formatChecked(seconds: ULong): String =
    DateFormat.getDateTimeInstance(DateFormat.MEDIUM, DateFormat.SHORT).format(Date(seconds.toLong() * 1000L))

/** Ad and tracker blocking: the switch, the lists, updating them, and the sites it is off for. */
@Composable
internal fun ShieldsSection(store: BrowserStore) {
    val version = store.settingsVersion
    val enabled = remember(version) { store.shields.enabled() }
    val lastChecked = remember(version) { store.shields.lastChecked() }
    val hasLists = remember(version) { store.shields.hasLists() }
    val sites = remember(version) { store.shields.allowedSites() }
    val lists = remember { filterLists() }
    val updating = store.listsUpdating
    val checkedText = if (lastChecked == null) {
        stringResource(R.string.settings_shields_never_checked)
    } else {
        stringResource(R.string.settings_shields_checked, formatChecked(lastChecked))
    }
    SettingsGroup {
        SettingsCard {
            SettingsSwitchRow(
                title = stringResource(R.string.settings_shields_enabled),
                summary = stringResource(R.string.settings_shields_enabled_summary),
                checked = enabled,
                onCheckedChange = { on -> store.setShieldsEnabled(on) },
            )
        }
    }
    SettingsGroup {
        SettingsCard {
            SettingsRow(
                title = pluralStringResource(R.plurals.settings_shields_lists, lists.size, lists.size),
                summary = lists.joinToString(", ") { it.name },
            )
            SettingsRow(
                title = checkedText,
                summary = if (hasLists) null else stringResource(R.string.settings_shields_no_lists),
            )
        }
        Spacer(Modifier.height(16.dp))
        SettingsButton(
            text = stringResource(
                if (updating) R.string.settings_shields_updating else R.string.settings_shields_update_now,
            ),
            onClick = { store.updateListsNow() },
            icon = "reload",
            spinning = updating,
            enabled = !updating,
        )
    }
    SettingsGroup(stringResource(R.string.settings_shields_sites_heading)) {
        if (sites.isEmpty()) {
            SettingsNote(stringResource(R.string.settings_shields_sites_empty))
        } else {
            SettingsCard {
                sites.forEach { host ->
                    key(host) {
                        AllowedSiteRow(host = host, onTurnOn = { store.setSiteBlocking("https://$host/", true) })
                    }
                }
            }
        }
        SettingsNote(stringResource(R.string.settings_shields_sites_hint))
    }
}

@Composable
private fun AllowedSiteRow(host: String, onTurnOn: () -> Unit) {
    SettingsRow(
        title = host,
        trailing = {
            SettingsChip(
                text = stringResource(R.string.common_remove),
                onClick = onTurnOn,
                description = stringResource(R.string.settings_shields_site_remove_description, host),
            )
        },
    )
}
