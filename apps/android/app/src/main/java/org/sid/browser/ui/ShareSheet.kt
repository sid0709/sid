package org.sid.browser.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import org.sid.browser.R
import uniffi.sid_mobile.displayHost
import uniffi.sid_mobile.shareableLink

/** The longest piece of a removed parameter the hint quotes. */
private const val MOST_SAMPLE_CHARS = 60

/** A link as it is copied or shared: without its tracking parameters, with how many went and one of them as a sample. */
internal class CleanedLink(val link: String, val removed: Int, val sample: String)

/** What [shareableLink] leaves of [address], and which `name=value` parts of its query that took away. */
internal fun cleanedLink(address: String): CleanedLink {
    val link = shareableLink(address)
    val kept = queryParts(link).toSet()
    val gone = queryParts(address).filter { part -> part !in kept }
    return CleanedLink(link, gone.size, gone.firstOrNull().orEmpty().take(MOST_SAMPLE_CHARS))
}

private fun queryParts(address: String): List<String> =
    address.substringAfter('?', "").substringBefore('#').split('&').filter { part -> part.isNotEmpty() }

/**
 * The inside of the share sheet (the design's `openShare`): the link as it goes out, a note on what was cut from it, and
 * the ways to send it on. It has no window of its own: the page menu and the link sheet show it in theirs, so the sheet
 * does not slide away and back when it changes. Every button closes [sheet] and then does its work.
 */
@Composable
internal fun ShareSheetBody(
    sheet: SheetState,
    title: String,
    address: String,
    onCopy: () -> Unit,
    onShare: () -> Unit,
    onSendToDevice: (() -> Unit)?,
) {
    val cleaned = remember(address) { cleanedLink(address) }
    val host = displayHost(address)
    SheetHeader(
        title = stringResource(R.string.link_share_link),
        subtitle = title.ifEmpty { host }.ifEmpty { null },
        leading = { SiteFav(host = host, label = title.ifEmpty { host }) },
    )
    Box(Modifier.fillMaxWidth().clip(RoundedCornerShape(18.dp)).background(sid.wash).padding(horizontal = 16.dp, vertical = 14.dp)) {
        SheetText(cleaned.link, 13f, color = sid.muted, lineHeight = 1.55f, mono = true)
    }
    if (cleaned.removed > 0) {
        Row(Modifier.padding(start = 4.dp, end = 4.dp, top = 8.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            SidIcon("shield", size = 24.dp, tint = sid.muted)
            SheetText(cleanedNote(cleaned), 12.5f, Modifier.weight(1f), color = sid.muted, lineHeight = 1.5f, maxLines = Int.MAX_VALUE)
        }
    }
    Spacer(Modifier.height(16.dp))
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        SheetButton(
            text = stringResource(R.string.common_copy_link),
            icon = "copy",
            kind = SheetButtonKind.Primary,
            onClick = {
                sheet.dismiss()
                onCopy()
            },
        )
        SheetButton(
            text = stringResource(R.string.sheets_share_other_apps),
            icon = "share",
            onClick = {
                sheet.dismiss()
                onShare()
            },
        )
        if (onSendToDevice != null) {
            SheetButton(
                text = stringResource(R.string.sheets_share_other_device),
                icon = "desktop",
                onClick = {
                    sheet.dismiss()
                    onSendToDevice()
                },
            )
        }
    }
}

/** "Sharing without 2 tracking parameters. The original had values like utm_source=x." with the sample in a code face. */
@Composable
private fun cleanedNote(cleaned: CleanedLink): AnnotatedString {
    val text = pluralStringResource(R.plurals.sheets_share_cleaned, cleaned.removed, cleaned.removed, cleaned.sample)
    val at = if (cleaned.sample.isEmpty()) -1 else text.indexOf(cleaned.sample)
    return buildAnnotatedString {
        if (at < 0) {
            append(text)
        } else {
            append(text.substring(0, at))
            withStyle(SpanStyle(fontFamily = FontFamily.Monospace)) { append(cleaned.sample) }
            append(text.substring(at + cleaned.sample.length))
        }
    }
}
