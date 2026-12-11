package org.sid.browser.ui

import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import org.sid.browser.R

/** The address menu of a long press on the pill: copy, share (when a page is shown) and paste and go. */
@Composable
internal fun PillMenu(
    expanded: Boolean,
    hasPage: Boolean,
    below: Boolean,
    onDismiss: () -> Unit,
    onCopy: () -> Unit,
    onShare: () -> Unit,
    onPaste: () -> Unit,
) {
    ChromePopover(expanded = expanded, onDismiss = onDismiss, below = below) {
        if (hasPage) {
            ChromeMenuItem(stringResource(R.string.chrome_copy_address), onClick = { onDismiss(); onCopy() }, icon = "copy")
            ChromeMenuItem(stringResource(R.string.chrome_share), onClick = { onDismiss(); onShare() }, icon = "share")
        }
        ChromeMenuItem(stringResource(R.string.chrome_paste_go), onClick = { onDismiss(); onPaste() }, icon = "link")
    }
}

/** The pages behind the one showing, as a popover of the back button: each row jumps there. */
@Composable
internal fun BackHistoryMenu(
    expanded: Boolean,
    stops: List<HistoryStop>,
    onDismiss: () -> Unit,
    onGoTo: (Int) -> Unit,
) {
    ChromePopover(expanded = expanded, onDismiss = onDismiss) {
        ChromeMenuHeading(stringResource(R.string.chrome_back_history))
        stops.forEach { stop ->
            ChromeMenuItem(
                label = stop.title,
                detail = stop.host,
                onClick = {
                    onDismiss()
                    onGoTo(stop.offset)
                },
                leading = { SiteFav(host = stop.host, label = stop.host, size = 18.dp, radius = 6.dp, fontSize = 10.sp) },
            )
        }
    }
}

/** What a long press on the tabs button offers: a new tab, a new private tab, closing this one, bringing one back. */
@Composable
internal fun TabsMenu(
    expanded: Boolean,
    privateAvailable: Boolean,
    reopenable: Boolean,
    onDismiss: () -> Unit,
    onNewTab: () -> Unit,
    onNewPrivateTab: () -> Unit,
    onCloseTab: () -> Unit,
    onReopenTab: () -> Unit,
) {
    ChromePopover(expanded = expanded, onDismiss = onDismiss) {
        ChromeMenuItem(stringResource(R.string.common_new_tab), onClick = { onDismiss(); onNewTab() }, icon = "plus")
        if (privateAvailable) {
            ChromeMenuItem(stringResource(R.string.chrome_new_private_tab), onClick = { onDismiss(); onNewPrivateTab() }, icon = "mask")
        }
        ChromeMenuDivider()
        ChromeMenuItem(stringResource(R.string.chrome_close_tab), onClick = { onDismiss(); onCloseTab() }, icon = "x")
        ChromeMenuItem(
            stringResource(R.string.chrome_reopen_tab),
            onClick = { onDismiss(); onReopenTab() },
            icon = "undo",
            enabled = reopenable,
        )
    }
}
