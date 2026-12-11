package org.sid.browser.ui.library

import android.content.ActivityNotFoundException
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import org.sid.browser.BrowserStore
import org.sid.browser.R
import org.sid.browser.ui.SidIcon
import org.sid.browser.ui.sid
import uniffi.sid_mobile.shareableLink

/** The entries every page row's menu shares: open in a new tab, in a private tab, copy the link, share it. */
@Composable
internal fun PageMenuItems(
    store: BrowserStore,
    title: String,
    address: String,
    close: () -> Unit,
    onOpenInNewTab: (String, Boolean) -> Unit,
    onMessage: (String) -> Unit,
) {
    val context = LocalContext.current
    val copied = stringResource(R.string.library_link_copied)
    PopItem("plus", stringResource(R.string.common_open_in_new_tab), onClick = {
        close()
        onOpenInNewTab(address, false)
    })
    if (store.privateSupported) {
        PopItem("mask", stringResource(R.string.common_open_in_private_tab), onClick = {
            close()
            onOpenInNewTab(address, true)
        })
    }
    PopItem("copy", stringResource(R.string.common_copy_link), onClick = {
        close()
        copyLinkToClipboard(context, address)
        onMessage(copied)
    })
    PopItem("share", stringResource(R.string.common_share), onClick = {
        close()
        shareLink(context, title, address)
    })
}

/**
 * One choice of a list of choices (the design's `.row`): its [label], and a check in the accent colour when it is
 * [selected]. A tap target at least 54 dp high.
 */
@Composable
internal fun LibraryRadioRow(label: String, selected: Boolean, onSelect: () -> Unit) {
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 54.dp)
            .tappable(Color.Transparent, sid.pill, role = Role.RadioButton, selected = selected, onClick = onSelect)
            .padding(horizontal = 16.dp),
        horizontalArrangement = Arrangement.spacedBy(14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        LibText(label, 15.5f, Modifier.weight(1f), maxLines = 2)
        if (selected) SidIcon("check", size = 22.dp, tint = sid.accent)
    }
}

/** Puts the link, without tracking parameters, on the clipboard. */
internal fun copyLinkToClipboard(context: Context, address: String) {
    val clipboard = context.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager ?: return
    clipboard.setPrimaryClip(ClipData.newPlainText(context.getString(R.string.app_name), shareableLink(address)))
}

/** Opens the system share sheet with the link, without tracking parameters. */
internal fun shareLink(context: Context, title: String, address: String) {
    val send = Intent(Intent.ACTION_SEND).apply {
        type = "text/plain"
        putExtra(Intent.EXTRA_TEXT, shareableLink(address))
        if (title.isNotBlank()) putExtra(Intent.EXTRA_SUBJECT, title)
    }
    try {
        context.startActivity(Intent.createChooser(send, context.getString(R.string.common_share)))
    } catch (ignored: ActivityNotFoundException) {
        // No app can take shared text: there is nothing more to do.
    }
}
