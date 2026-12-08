package org.sid.browser.ui

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import org.sid.browser.R
import uniffi.sid_mobile.displayHost
import uniffi.sid_mobile.isWebPage

/** What a long press in a page landed on: a link, an image, or an image inside a link. */
internal data class LinkTarget(val linkUrl: String?, val imageUrl: String?)

/** The longest text shown for an address. A `data:` image address can be huge. */
private const val MOST_ADDRESS_CHARS = 160

/**
 * The sheet a long press on a link or an image opens (the design's link sheet). Every entry starts the sheet's slide away
 * and does its work at once, so the caller's callbacks need not close the sheet; [onDismiss] runs when it is gone. "Share
 * link" shows the share sheet in the same sheet.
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
    val sheet = rememberSheetState()
    var sharing by remember { mutableStateOf(false) }
    val label = stringResource(
        when {
            sharing -> R.string.link_share_link
            link != null -> R.string.link_section_link
            else -> R.string.link_section_image
        },
    )

    SidSheet(onDismiss = onDismiss, label = label, state = sheet) {
        AnimatedContent(
            targetState = sharing && link != null,
            transitionSpec = { fadeIn(tween(180, delayMillis = 90)) togetherWith fadeOut(tween(90)) },
            label = "linkPage",
        ) { share ->
            Column {
                if (share && link != null) {
                    val sendLink: (() -> Unit)? = if (onSendToDevice != null && isWebPage(link)) ({ onSendToDevice(link) }) else null
                    ShareSheetBody(
                        sheet = sheet,
                        title = "",
                        address = link,
                        onCopy = { onCopyLink(link) },
                        onShare = { onShare(link) },
                        onSendToDevice = sendLink,
                    )
                } else {
                    LinkBody(sheet, link, image, privateAvailable, onOpenInNewTab, onOpenInPrivateTab, onCopyLink, onSendToDevice, onDownloadImage, onOpenImageInNewTab) {
                        sharing = true
                    }
                }
            }
        }
    }
}

@Composable
private fun LinkBody(
    sheet: SheetState,
    link: String?,
    image: String?,
    privateAvailable: Boolean,
    onOpenInNewTab: (String) -> Unit,
    onOpenInPrivateTab: (String) -> Unit,
    onCopyLink: (String) -> Unit,
    onSendToDevice: ((String) -> Unit)?,
    onDownloadImage: (String) -> Unit,
    onOpenImageInNewTab: (String) -> Unit,
    onShare: () -> Unit,
) {
    val address = link ?: image.orEmpty()
    val host = displayHost(address)
    val shown = shortAddress(address)
    SheetHeader(
        title = host.ifEmpty { shown },
        subtitle = shown.takeIf { host.isNotEmpty() && it != host },
        leading = { SiteFav(host = host) },
    )
    if (link != null) {
        if (image != null) SheetCaption(stringResource(R.string.link_section_link))
        val cleaned = remember(link) { cleanedLink(link) }
        SheetList {
            row {
                SheetRow(stringResource(R.string.common_open_in_new_tab), icon = "plus") {
                    sheet.dismiss()
                    onOpenInNewTab(link)
                }
            }
            if (privateAvailable) {
                row {
                    SheetRow(stringResource(R.string.common_open_in_private_tab), icon = "mask") {
                        sheet.dismiss()
                        onOpenInPrivateTab(link)
                    }
                }
            }
            row {
                SheetRow(
                    label = stringResource(R.string.common_copy_link),
                    icon = "copy",
                    small = if (cleaned.removed > 0) pluralStringResource(R.plurals.sheets_link_copy_cleaned, cleaned.removed, cleaned.removed) else null,
                ) {
                    sheet.dismiss()
                    onCopyLink(link)
                }
            }
            row { SheetRow(stringResource(R.string.link_share_link), icon = "share", onClick = onShare) }
            if (onSendToDevice != null && isWebPage(link)) {
                row {
                    SheetRow(stringResource(R.string.sync_send_title), icon = "desktop") {
                        sheet.dismiss()
                        onSendToDevice(link)
                    }
                }
            }
        }
    }
    if (image != null) {
        if (link != null) {
            Spacer(Modifier.height(12.dp))
            SheetCaption(stringResource(R.string.link_section_image))
        }
        SheetList {
            row {
                SheetRow(stringResource(R.string.link_download_image), icon = "download") {
                    sheet.dismiss()
                    onDownloadImage(image)
                }
            }
            row {
                SheetRow(stringResource(R.string.link_open_image_in_new_tab), icon = "ext") {
                    sheet.dismiss()
                    onOpenImageInNewTab(image)
                }
            }
        }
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
