package org.sid.browser.ui.settings

import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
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
    SettingsGroup {
        if (entries.isEmpty()) {
            SettingsNote(stringResource(R.string.settings_permissions_empty))
        } else {
            SettingsCard {
                entries.forEach { entry ->
                    key("${entry.origin}|${entry.permission.name}") {
                        PermissionRow(
                            entry = entry,
                            onReset = {
                                store.library.setPermissionState(
                                    entry.origin,
                                    entry.permission,
                                    MobilePermissionState.ASK,
                                )
                                store.libraryChanged()
                            },
                        )
                    }
                }
            }
            Spacer(Modifier.height(16.dp))
            SettingsButton(
                text = stringResource(R.string.settings_permissions_reset_all),
                onClick = { confirmingReset = true },
                look = ButtonLook.Danger,
                icon = "undo",
            )
        }
    }
    SettingsSheet(visible = confirmingReset, onDismiss = { confirmingReset = false }) {
        SettingsSheetText(
            title = stringResource(R.string.settings_permissions_reset_all_title),
            message = stringResource(R.string.settings_permissions_reset_all_message),
        )
        SettingsSheetButtons(
            confirm = stringResource(R.string.settings_permissions_reset_all),
            onConfirm = {
                confirmingReset = false
                store.library.resetSitePermissions()
                store.libraryChanged()
            },
            onSecondary = { confirmingReset = false },
            danger = true,
        )
    }
}

@Composable
private fun PermissionRow(entry: MobileSitePermission, onReset: () -> Unit) {
    val permission = stringResource(permissionName(entry.permission))
    val state = stringResource(stateName(entry.state))
    SettingsRow(
        title = entry.origin,
        summary = stringResource(R.string.settings_permissions_row, permission, state),
        trailing = {
            SettingsChip(
                text = stringResource(R.string.settings_permissions_reset),
                onClick = onReset,
                description = stringResource(R.string.settings_permissions_reset_description, permission, entry.origin),
            )
        },
    )
}
