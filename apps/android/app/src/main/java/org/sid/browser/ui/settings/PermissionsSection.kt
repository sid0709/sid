package org.sid.browser.ui.settings

import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ListItem
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import org.sid.browser.BrowserStore
import org.sid.browser.R
import uniffi.sid_mobile.MobilePermission
import uniffi.sid_mobile.MobilePermissionState
import uniffi.sid_mobile.MobileSitePermission

@StringRes
private fun permissionName(permission: MobilePermission): Int = when (permission) {
    MobilePermission.CAMERA -> R.string.settings_permission_camera
    MobilePermission.MICROPHONE -> R.string.settings_permission_microphone
    MobilePermission.LOCATION -> R.string.settings_permission_location
}

@StringRes
private fun stateName(state: MobilePermissionState): Int = when (state) {
    MobilePermissionState.ASK -> R.string.settings_permission_state_ask
    MobilePermissionState.ALLOW -> R.string.settings_permission_state_allowed
    MobilePermissionState.BLOCK -> R.string.settings_permission_state_blocked
}

/** What sites were allowed or blocked to use the camera, the microphone and the location. */
@Composable
internal fun PermissionsSection(store: BrowserStore) {
    val entries = remember(store.libraryVersion) { store.library.sitePermissions() }
    var confirmingReset by rememberSaveable { mutableStateOf(false) }
    Column {
        if (entries.isEmpty()) {
            SettingsNote(stringResource(R.string.settings_permissions_empty))
        } else {
            entries.forEach { entry ->
                key("${entry.origin}|${entry.permission.name}") {
                    PermissionRow(
                        entry = entry,
                        onReset = {
                            store.library.setPermissionState(entry.origin, entry.permission, MobilePermissionState.ASK)
                            store.libraryChanged()
                        },
                    )
                }
            }
            TextButton(
                onClick = { confirmingReset = true },
                modifier = Modifier.padding(horizontal = 8.dp, vertical = 8.dp).heightIn(min = 48.dp),
            ) { Text(stringResource(R.string.settings_permissions_reset_all)) }
        }
    }
    if (confirmingReset) {
        AlertDialog(
            onDismissRequest = { confirmingReset = false },
            title = { Text(stringResource(R.string.settings_permissions_reset_all_title)) },
            text = { Text(stringResource(R.string.settings_permissions_reset_all_message)) },
            confirmButton = {
                TextButton(onClick = {
                    confirmingReset = false
                    store.library.resetSitePermissions()
                    store.libraryChanged()
                }) { Text(stringResource(R.string.settings_permissions_reset_all)) }
            },
            dismissButton = {
                TextButton(onClick = { confirmingReset = false }) { Text(stringResource(R.string.common_cancel)) }
            },
        )
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun PermissionRow(entry: MobileSitePermission, onReset: () -> Unit) {
    val permission = stringResource(permissionName(entry.permission))
    val state = stringResource(stateName(entry.state))
    val description = stringResource(R.string.settings_permissions_reset_description, permission, entry.origin)
    ListItem(
        headlineContent = { Text(entry.origin) },
        supportingContent = { Text(stringResource(R.string.settings_permissions_row, permission, state)) },
        trailingContent = {
            TextButton(
                onClick = onReset,
                modifier = Modifier.semantics { contentDescription = description },
            ) { Text(stringResource(R.string.settings_permissions_reset)) }
        },
        colors = ListItemDefaults.colors(containerColor = Color.Transparent),
    )
}
