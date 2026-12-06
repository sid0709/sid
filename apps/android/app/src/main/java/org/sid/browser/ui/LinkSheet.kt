@file:OptIn(ExperimentalMaterial3Api::class)

package org.sid.browser.ui

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.ContentCopy
import androidx.compose.material.icons.filled.FileDownload
import androidx.compose.material.icons.filled.Image
import androidx.compose.material.icons.filled.Share
import androidx.compose.material.icons.filled.Tab
import androidx.compose.material.icons.filled.VisibilityOff
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import org.sid.browser.R
import uniffi.sid_mobile.displayHost
import uniffi.sid_mobile.isWebPage

/** What a long press in a page landed on: a link, an image, or an image inside a link. */
internal data class LinkTarget(val linkUrl: String?, val imageUrl: String?)

/** The longest text shown for an address. A `data:` image address can be huge. */
private const val MOST_ADDRESS_CHARS = 160

/**
 * The sheet a long press on a link or an image opens. Every entry calls its callback and then [onDismiss], so the
 * caller's callbacks need not close the sheet.
 */
@Composable
internal fun LinkSheet(
    target: LinkTarget,
    privateAvailable: Boolean,
    onOpenInNewTab: (String) -> Unit,
    onOpenInPrivateTab: (String) -> Unit,
    onCopyLink: (String) -> Unit,
    onShare: (String) -> Unit,
    onSendToDevice: ((String) -> Unit)?,
    onDownloadImage: (String) -> Unit,
    onOpenImageInNewTab: (String) -> Unit,
    onDismiss: () -> Unit,
) {
    val link = target.linkUrl?.takeIf { it.isNotEmpty() }
    val image = target.imageUrl?.takeIf { it.isNotEmpty() }
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)

    ModalBottomSheet(onDismissRequest = onDismiss, sheetState = sheetState) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(bottom = 16.dp),
        ) {
            Text(
                text = shortAddress(link ?: image.orEmpty()),
                style = MaterialTheme.typography.titleMedium,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.padding(horizontal = 24.dp, vertical = 8.dp),
            )
            HorizontalDivider()
            if (link != null) {
                if (image != null) SectionLabel(R.string.link_section_link)
                SheetRow(Icons.Filled.Tab, R.string.common_open_in_new_tab) {
                    onOpenInNewTab(link)
                    onDismiss()
                }
                if (privateAvailable) {
                    SheetRow(Icons.Filled.VisibilityOff, R.string.common_open_in_private_tab) {
                        onOpenInPrivateTab(link)
                        onDismiss()
                    }
                }
                SheetRow(Icons.Filled.ContentCopy, R.string.common_copy_link) {
                    onCopyLink(link)
                    onDismiss()
                }
                SheetRow(Icons.Filled.Share, R.string.link_share_link) {
                    onShare(link)
                    onDismiss()
                }
                if (onSendToDevice != null && isWebPage(link)) {
                    SheetRow(Icons.Filled.Share, R.string.sync_send_title) {
                        onSendToDevice(link)
                        onDismiss()
                    }
                }
            }
            if (image != null) {
                if (link != null) {
                    HorizontalDivider()
                    SectionLabel(R.string.link_section_image)
                }
                SheetRow(Icons.Filled.FileDownload, R.string.link_download_image) {
                    onDownloadImage(image)
                    onDismiss()
                }
                SheetRow(Icons.Filled.Image, R.string.link_open_image_in_new_tab) {
                    onOpenImageInNewTab(image)
                    onDismiss()
                }
            }
        }
    }
}

/** A small heading over a group of entries, shown when the sheet has both link and image entries. */
@Composable
private fun SectionLabel(text: Int) {
    Text(
        text = stringResource(text),
        style = MaterialTheme.typography.labelLarge,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
        modifier = Modifier
            .padding(start = 24.dp, end = 24.dp, top = 12.dp, bottom = 4.dp)
            .semantics { heading() },
    )
}

/** One entry: a leading icon and a label, at least 56 dp tall. */
@Composable
private fun SheetRow(icon: ImageVector, label: Int, onClick: () -> Unit) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 56.dp)
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 24.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(
            imageVector = icon,
            contentDescription = null,
            tint = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        Spacer(modifier = Modifier.width(16.dp))
        Text(text = stringResource(label), style = MaterialTheme.typography.bodyLarge)
    }
}

/** An address as host and path (no scheme, fragment or `www.`), cut to a sane length. */
private fun shortAddress(address: String): String {
    val host = displayHost(address)
    val shown = if (host.isEmpty()) {
        address
    } else {
        val path = address.substringAfter("://", "").substringAfter('/', "").substringBefore('#')
        if (path.isEmpty()) host else "$host/$path"
    }
    return shown.take(MOST_ADDRESS_CHARS)
}
