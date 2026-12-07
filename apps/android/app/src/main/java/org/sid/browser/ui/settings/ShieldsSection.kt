package org.sid.browser.ui.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.ListItem
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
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
@OptIn(ExperimentalMaterial3Api::class)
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
    Column {
        SettingsSwitchRow(
            title = stringResource(R.string.settings_shields_enabled),
            summary = stringResource(R.string.settings_shields_enabled_summary),
            checked = enabled,
            onCheckedChange = { on -> store.setShieldsEnabled(on) },
        )
        HorizontalDivider(Modifier.padding(vertical = 8.dp))
        ListItem(
            headlineContent = {
                Text(pluralStringResource(R.plurals.settings_shields_lists, lists.size, lists.size))
            },
            supportingContent = { Text(lists.joinToString(", ") { it.name }) },
            colors = ListItemDefaults.colors(containerColor = Color.Transparent),
        )
        val noLists: @Composable () -> Unit = { Text(stringResource(R.string.settings_shields_no_lists)) }
        ListItem(
            headlineContent = { Text(checkedText) },
            supportingContent = if (hasLists) null else noLists,
            colors = ListItemDefaults.colors(containerColor = Color.Transparent),
        )
        Row(
            modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.Start,
        ) {
            Button(
                onClick = { store.updateListsNow() },
                enabled = !updating,
                modifier = Modifier.heightIn(min = 48.dp),
            ) {
                if (updating) {
                    CircularProgressIndicator(modifier = Modifier.size(18.dp), strokeWidth = 2.dp)
                    Spacer(Modifier.width(8.dp))
                }
                Text(
                    stringResource(
                        if (updating) R.string.settings_shields_updating else R.string.settings_shields_update_now,
                    ),
                )
            }
        }
        HorizontalDivider(Modifier.padding(vertical = 8.dp))
        SettingsHeading(stringResource(R.string.settings_shields_sites_heading))
        if (sites.isEmpty()) {
            SettingsNote(stringResource(R.string.settings_shields_sites_empty))
        } else {
            sites.forEach { host ->
                key(host) { AllowedSiteRow(host = host, onTurnOn = { store.setSiteBlocking("https://$host/", true) }) }
            }
        }
        SettingsNote(stringResource(R.string.settings_shields_sites_hint))
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun AllowedSiteRow(host: String, onTurnOn: () -> Unit) {
    val description = stringResource(R.string.settings_shields_site_remove_description, host)
    ListItem(
        headlineContent = { Text(host) },
        trailingContent = {
            TextButton(
                onClick = onTurnOn,
                modifier = Modifier.semantics { contentDescription = description },
            ) { Text(stringResource(R.string.common_remove)) }
        },
        colors = ListItemDefaults.colors(containerColor = Color.Transparent),
    )
}
