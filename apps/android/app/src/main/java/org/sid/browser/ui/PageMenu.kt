package org.sid.browser.ui

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowForward
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.Share
import androidx.compose.material.icons.filled.Star
import androidx.compose.material.icons.filled.StarBorder
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.ListItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import org.sid.browser.BrowserStore
import org.sid.browser.R
import uniffi.sid_mobile.isWebPage
import uniffi.sid_mobile.syncEnabled
import uniffi.sid_mobile.textSizes

/** The page menu: page actions on top, then tabs, library, page tools and settings. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun PageMenu(
    store: BrowserStore,
    onDismiss: () -> Unit,
    onOverlay: (Overlay) -> Unit,
    onBookmark: () -> Unit,
    onSendToDevice: () -> Unit,
    onTextSize: () -> Unit,
) {
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    val tab = store.state.active
    val address = tab?.address.orEmpty()
    val onPage = tab != null && isWebPage(address)
    val bookmarked = remember(store.libraryVersion, address) { onPage && store.library.isBookmarked(address) }
    val desktop = remember(store.libraryVersion, address) { onPage && store.library.usesDesktopSite(address) }
    val blocking = remember(store.settingsVersion, address) { onPage && store.shields.blockingFor(address) }
    val shieldsOn = remember(store.settingsVersion) { store.shields.enabled() }
    val size = remember(store.libraryVersion, address) { store.library.textSize(address) }
    val sync = !store.state.privateMode && syncEnabled()

    ModalBottomSheet(onDismissRequest = onDismiss, sheetState = sheetState) {
        Column(Modifier.verticalScroll(rememberScrollState())) {
            Row(Modifier.fillMaxWidth().padding(horizontal = 8.dp), horizontalArrangement = Arrangement.SpaceEvenly) {
                QuickAction(
                    Icons.AutoMirrored.Filled.ArrowForward,
                    stringResource(R.string.browser_forward),
                    enabled = tab?.canGoForward == true,
                    modifier = Modifier.weight(1f),
                ) {
                    store.goForward()
                    onDismiss()
                }
                QuickAction(
                    if (tab?.loading == true) Icons.Filled.Close else Icons.Filled.Refresh,
                    stringResource(if (tab?.loading == true) R.string.browser_stop else R.string.browser_reload),
                    enabled = onPage,
                    modifier = Modifier.weight(1f),
                ) {
                    store.reloadOrStop()
                    onDismiss()
                }
                QuickAction(
                    if (bookmarked) Icons.Filled.Star else Icons.Filled.StarBorder,
                    stringResource(if (bookmarked) R.string.menu_edit_bookmark else R.string.menu_add_bookmark),
                    enabled = onPage,
                    modifier = Modifier.weight(1f),
                ) {
                    onDismiss()
                    onBookmark()
                }
                QuickAction(
                    Icons.Filled.Share,
                    stringResource(R.string.common_share),
                    enabled = onPage,
                    modifier = Modifier.weight(1f),
                ) {
                    onDismiss()
                    store.actions.sharePage()
                }
            }
            HorizontalDivider()
            MenuRow(stringResource(R.string.common_new_tab)) {
                onDismiss()
                store.openTab()
            }
            if (store.privateSupported) {
                MenuRow(stringResource(R.string.common_new_private_tab)) {
                    onDismiss()
                    store.openTab(inPrivate = true)
                }
            }
            HorizontalDivider()
            MenuRow(stringResource(R.string.menu_bookmarks)) { onOverlay(Overlay.Bookmarks) }
            MenuRow(stringResource(R.string.menu_history)) { onOverlay(Overlay.History) }
            MenuRow(stringResource(R.string.menu_reading_list)) { onOverlay(Overlay.ReadingList) }
            MenuRow(stringResource(R.string.menu_downloads)) { onOverlay(Overlay.Downloads) }
            if (sync) MenuRow(stringResource(R.string.menu_other_devices)) { onOverlay(Overlay.RemoteTabs) }
            if (onPage) {
                HorizontalDivider()
                MenuRow(stringResource(R.string.menu_add_reading_list)) {
                    onDismiss()
                    store.actions.addToReadingList()
                }
                MenuRow(stringResource(R.string.menu_find)) {
                    onDismiss()
                    store.actions.openFind()
                }
                MenuRow(
                    stringResource(R.string.menu_text_size),
                    supporting = stringResource(R.string.menu_percent, size.toInt()),
                ) {
                    onDismiss()
                    onTextSize()
                }
                MenuSwitch(stringResource(R.string.menu_desktop_site), desktop, supporting = null) {
                    onDismiss()
                    store.actions.toggleDesktopSite()
                }
                val blockedNow = store.blockedCount()
                MenuSwitch(
                    stringResource(R.string.menu_shields_site),
                    blocking,
                    supporting = when {
                        !shieldsOn -> stringResource(R.string.menu_shields_off_global)
                        else -> pluralStringResource(R.plurals.menu_shields_blocked, blockedNow, blockedNow)
                    },
                    enabled = shieldsOn,
                ) {
                    onDismiss()
                    store.setSiteBlocking(address, !blocking)
                }
                MenuRow(stringResource(R.string.menu_open_with)) {
                    onDismiss()
                    store.actions.openInOtherApp()
                }
                if (sync) {
                    MenuRow(stringResource(R.string.menu_send_to_device)) {
                        onDismiss()
                        onSendToDevice()
                    }
                }
            }
            HorizontalDivider()
            MenuRow(stringResource(R.string.menu_settings)) { onOverlay(Overlay.Settings) }
            Spacer(Modifier.height(16.dp))
        }
    }
}

@Composable
private fun QuickAction(
    icon: ImageVector,
    label: String,
    enabled: Boolean,
    modifier: Modifier = Modifier,
    onClick: () -> Unit,
) {
    Column(
        modifier
            .heightIn(min = 64.dp)
            .clickable(enabled = enabled, role = Role.Button, onClick = onClick)
            .padding(vertical = 8.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        val tint = if (enabled) MaterialTheme.colorScheme.onSurface else MaterialTheme.colorScheme.onSurface.copy(alpha = 0.38f)
        Icon(icon, contentDescription = null, tint = tint)
        Text(label, style = MaterialTheme.typography.labelMedium, color = tint, textAlign = TextAlign.Center)
    }
}

@Composable
private fun MenuRow(label: String, supporting: String? = null, onClick: () -> Unit) {
    if (supporting == null) {
        ListItem(
            headlineContent = { Text(label) },
            modifier = Modifier.clickable(role = Role.Button, onClick = onClick),
        )
    } else {
        ListItem(
            headlineContent = { Text(label) },
            supportingContent = { Text(supporting) },
            modifier = Modifier.clickable(role = Role.Button, onClick = onClick),
        )
    }
}

@Composable
private fun MenuSwitch(
    label: String,
    checked: Boolean,
    supporting: String?,
    enabled: Boolean = true,
    onToggle: () -> Unit,
) {
    val toggle = Modifier.toggleable(
        value = checked,
        enabled = enabled,
        role = Role.Switch,
        onValueChange = { onToggle() },
    )
    if (supporting == null) {
        ListItem(
            headlineContent = { Text(label) },
            trailingContent = { Switch(checked = checked, onCheckedChange = null, enabled = enabled) },
            modifier = toggle,
        )
    } else {
        ListItem(
            headlineContent = { Text(label) },
            supportingContent = { Text(supporting) },
            trailingContent = { Switch(checked = checked, onCheckedChange = null, enabled = enabled) },
            modifier = toggle,
        )
    }
}

/** A choice of text size for the site in front (the steps come from the bridge). */
@Composable
internal fun TextSizeDialog(current: UInt, onPick: (UInt) -> Unit, onDismiss: () -> Unit) {
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(stringResource(R.string.menu_text_size)) },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState())) {
                for (step in textSizes()) {
                    Row(
                        Modifier
                            .fillMaxWidth()
                            .heightIn(min = 48.dp)
                            .selectable(selected = step == current, role = Role.RadioButton, onClick = { onPick(step) }),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        RadioButton(selected = step == current, onClick = null)
                        Text(
                            stringResource(R.string.menu_percent, step.toInt()),
                            modifier = Modifier.padding(start = 12.dp),
                        )
                    }
                }
            }
        },
        confirmButton = { TextButton(onClick = onDismiss) { Text(stringResource(R.string.common_done)) } },
    )
}
