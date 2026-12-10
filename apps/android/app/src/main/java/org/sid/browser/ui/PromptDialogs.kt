package org.sid.browser.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import org.sid.browser.R
import uniffi.sid_mobile.MobileDownloadWarning
import uniffi.sid_mobile.MobilePermission

/**
 * The design's confirm sheet (`confirmSheet`): a title, the words in [body], then the button that does it and one that
 * does not. Closing the sheet any other way (scrim, back button, a drag) calls [onDismiss]. Whichever button is pressed,
 * the sheet slides away first and then its callback runs. [danger] draws the first button in the warning colour.
 */
@Composable
internal fun ConfirmSheet(
    title: String,
    okLabel: String,
    onOk: () -> Unit,
    noLabel: String,
    onNo: () -> Unit,
    onDismiss: () -> Unit,
    danger: Boolean = false,
    body: @Composable ColumnScope.() -> Unit,
) {
    val sheet = rememberSheetState()
    SidSheet(onDismiss = onDismiss, label = title, state = sheet) {
        Column(Modifier.padding(start = 4.dp, end = 4.dp, top = 4.dp, bottom = 6.dp)) {
            SheetText(title, 20f, Modifier.semantics { heading() }, weight = 700, spacing = -.02f)
            Spacer(Modifier.height(6.dp))
            body()
        }
        Spacer(Modifier.height(16.dp))
        Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
            SheetButton(okLabel, onClick = { sheet.dismiss(then = onOk) }, kind = if (danger) SheetButtonKind.Danger else SheetButtonKind.Primary)
            SheetButton(noLabel, onClick = { sheet.dismiss(then = onNo) })
        }
    }
}

/** The words of a confirm sheet: muted, with the design's loose line spacing. */
@Composable
private fun ConfirmText(text: String, danger: Boolean = false) {
    SheetText(text, 14f, color = if (danger) sid.danger else sid.muted, lineHeight = 1.55f)
}

/**
 * "example.org wants to use your camera": Allow or Block, and, when [canRemember] (never in a private tab), a switch to keep
 * the answer for the site. Closing the sheet any other way calls [onDismiss]; the caller treats that as Block without
 * remembering.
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

    ConfirmSheet(
        title = stringResource(R.string.prompt_permission_title),
        okLabel = stringResource(R.string.common_allow),
        onOk = { onDecision(true, keep) },
        noLabel = stringResource(R.string.common_block),
        onNo = { onDecision(false, keep) },
        onDismiss = onDismiss,
    ) {
        ConfirmText(permissionMessage(host, ordered))
        if (canRemember) {
            Spacer(Modifier.height(14.dp))
            SheetList {
                row {
                    SheetSwitchRow(
                        label = stringResource(R.string.prompt_permission_remember),
                        checked = rememberChoice,
                        onToggle = { rememberChoice = !rememberChoice },
                    )
                }
            }
        }
    }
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
 * Asks before a download that desktop browsers also ask about. A dangerous file draws the Download button in the warning
 * colour and the warning in it too.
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
    ConfirmSheet(
        title = stringResource(R.string.prompt_download_title),
        okLabel = stringResource(R.string.prompt_download_confirm),
        onOk = onDownload,
        noLabel = stringResource(R.string.common_cancel),
        onNo = onCancel,
        onDismiss = onCancel,
        danger = dangerous,
    ) {
        SheetText(fileName, 14f, weight = 700, lineHeight = 1.55f, maxLines = 2)
        if (host.isNotEmpty()) ConfirmText(stringResource(R.string.prompt_download_from, host))
        Spacer(Modifier.height(8.dp))
        ConfirmText(stringResource(message), danger = dangerous)
    }
}

/** Asks before the bookmarks of a file another app handed over are added. */
@Composable
internal fun ImportBookmarksSheet(name: String, onConfirm: () -> Unit, onCancel: () -> Unit) {
    ConfirmSheet(
        title = stringResource(R.string.browser_import_title),
        okLabel = stringResource(R.string.browser_import_confirm),
        onOk = onConfirm,
        noLabel = stringResource(R.string.common_cancel),
        onNo = onCancel,
        onDismiss = onCancel,
    ) {
        ConfirmText(stringResource(R.string.browser_import_message, name))
    }
}
