package org.sid.browser.ui

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.selection.toggleable
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.CameraAlt
import androidx.compose.material.icons.filled.LocationOn
import androidx.compose.material.icons.filled.Mic
import androidx.compose.material.icons.filled.Warning
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import org.sid.browser.R
import uniffi.sid_mobile.MobileDownloadWarning
import uniffi.sid_mobile.MobilePermission

/**
 * "example.org wants to use your camera": Allow or Block, and, when [canRemember] (never in a private tab),
 * a checkbox to keep the answer for the site. Closing the dialog any other way calls [onDismiss]; the caller
 * treats that as Block without remembering.
 */
@Composable
internal fun PermissionPromptDialog(
    host: String,
    permissions: List<MobilePermission>,
    canRemember: Boolean,
    onDecision: (allow: Boolean, remember: Boolean) -> Unit,
    onDismiss: () -> Unit,
) {
    var rememberChoice by remember { mutableStateOf(false) }
    val ordered = permissions.distinct().sortedBy { it.ordinal }
    val keep = canRemember && rememberChoice

    AlertDialog(
        onDismissRequest = onDismiss,
        icon = {
            val first = ordered.firstOrNull()
            if (first != null) {
                Icon(imageVector = permissionIcon(first), contentDescription = null)
            }
        },
        title = { Text(stringResource(R.string.prompt_permission_title)) },
        text = {
            Column {
                Text(text = permissionMessage(host, ordered), style = MaterialTheme.typography.bodyLarge)
                if (canRemember) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(min = 48.dp)
                            .toggleable(
                                value = rememberChoice,
                                role = Role.Checkbox,
                                onValueChange = { rememberChoice = it },
                            ),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Checkbox(checked = rememberChoice, onCheckedChange = null)
                        Spacer(modifier = Modifier.width(8.dp))
                        Text(
                            text = stringResource(R.string.prompt_permission_remember),
                            style = MaterialTheme.typography.bodyMedium,
                        )
                    }
                }
            }
        },
        confirmButton = {
            TextButton(onClick = { onDecision(true, keep) }) { Text(stringResource(R.string.common_allow)) }
        },
        dismissButton = {
            TextButton(onClick = { onDecision(false, keep) }) { Text(stringResource(R.string.common_block)) }
        },
    )
}

private fun permissionIcon(permission: MobilePermission): ImageVector = when (permission) {
    MobilePermission.CAMERA -> Icons.Filled.CameraAlt
    MobilePermission.MICROPHONE -> Icons.Filled.Mic
    MobilePermission.LOCATION -> Icons.Filled.LocationOn
}

private fun permissionName(permission: MobilePermission): Int = when (permission) {
    MobilePermission.CAMERA -> R.string.prompt_permission_camera
    MobilePermission.MICROPHONE -> R.string.prompt_permission_microphone
    MobilePermission.LOCATION -> R.string.prompt_permission_location
}

/** "example.org wants to use your camera and microphone." The names are joined the way the language does it. */
@Composable
private fun permissionMessage(host: String, permissions: List<MobilePermission>): String {
    val names = permissions.map { stringResource(permissionName(it)) }
    if (names.isEmpty()) return stringResource(R.string.prompt_permission_generic, host)
    val list = when (names.size) {
        1 -> names[0]
        2 -> stringResource(R.string.prompt_list_two, names[0], names[1])
        else -> stringResource(R.string.prompt_list_three, names[0], names[1], names[2])
    }
    return stringResource(R.string.prompt_permission_message, host, list)
}

/**
 * Asks before a download that desktop browsers also ask about. The safe choice, Cancel, is the filled button; for a
 * dangerous file the Download button is drawn in the error colour.
 */
@Composable
internal fun DownloadWarningDialog(
    fileName: String,
    host: String,
    warning: MobileDownloadWarning,
    onDownload: () -> Unit,
    onCancel: () -> Unit,
) {
    val dangerous = warning == MobileDownloadWarning.DANGEROUS
    val message = when (warning) {
        MobileDownloadWarning.DANGEROUS -> R.string.prompt_download_dangerous
        MobileDownloadWarning.INSECURE -> R.string.prompt_download_insecure
    }
    AlertDialog(
        onDismissRequest = onCancel,
        icon = { Icon(imageVector = Icons.Filled.Warning, contentDescription = null) },
        title = { Text(stringResource(R.string.prompt_download_title)) },
        text = {
            Column {
                Text(
                    text = fileName,
                    style = MaterialTheme.typography.titleSmall,
                    fontWeight = FontWeight.Bold,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
                if (host.isNotEmpty()) {
                    Text(
                        text = stringResource(R.string.prompt_download_from, host),
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                Spacer(modifier = Modifier.height(12.dp))
                Text(text = stringResource(message), style = MaterialTheme.typography.bodyMedium)
            }
        },
        confirmButton = {
            Button(onClick = onCancel) { Text(stringResource(R.string.common_cancel)) }
        },
        dismissButton = {
            TextButton(
                onClick = onDownload,
                colors = if (dangerous) {
                    ButtonDefaults.textButtonColors(contentColor = MaterialTheme.colorScheme.error)
                } else {
                    ButtonDefaults.textButtonColors()
                },
            ) { Text(stringResource(R.string.prompt_download_confirm)) }
        },
    )
}
