@file:OptIn(ExperimentalFoundationApi::class)

package org.sid.browser.ui

import android.graphics.Bitmap
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Close
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import org.sid.browser.R
import uniffi.sid_mobile.MobileTab
import uniffi.sid_mobile.displayHost

/** Width over height of a tab card's page preview. */
private const val PREVIEW_RATIO = 0.85f

/** The colours of one card. A private card is darker than a regular one in both themes. */
private class SwitcherCardPalette(
    val container: Color,
    val content: Color,
    val secondary: Color,
    val placeholder: Color,
)

@Composable
private fun cardPalette(isPrivate: Boolean): SwitcherCardPalette {
    val scheme = MaterialTheme.colorScheme
    val darkTheme = scheme.surface.luminance() < 0.5f
    return when {
        !isPrivate -> SwitcherCardPalette(
            container = scheme.surfaceContainerHigh,
            content = scheme.onSurface,
            secondary = scheme.onSurfaceVariant,
            placeholder = scheme.surfaceVariant,
        )
        darkTheme -> SwitcherCardPalette(
            container = scheme.surfaceContainerLowest,
            content = scheme.onSurface,
            secondary = scheme.onSurfaceVariant,
            placeholder = scheme.surfaceContainer,
        )
        else -> SwitcherCardPalette(
            container = scheme.inverseSurface,
            content = scheme.inverseOnSurface,
            secondary = scheme.inverseOnSurface.copy(alpha = 0.72f),
            placeholder = scheme.inverseOnSurface.copy(alpha = 0.12f),
        )
    }
}

/**
 * One card of the tab switcher: title, host, a close button, and the page preview. A tap selects the tab and a
 * long press opens a menu (Move to start, Close). The active card has a 2 dp border and is marked selected for
 * screen readers.
 */
@Composable
internal fun TabSwitcherCard(
    tab: MobileTab,
    active: Boolean,
    preview: Bitmap?,
    canMoveToStart: Boolean,
    onSelect: () -> Unit,
    onClose: () -> Unit,
    onMoveToStart: () -> Unit,
) {
    val host = remember(tab.address) { displayHost(tab.address) }
    val title = when {
        tab.isStartPage -> stringResource(R.string.tabs_new_tab_title)
        tab.title.isNotEmpty() -> tab.title
        host.isNotEmpty() -> host
        tab.address.isNotEmpty() -> tab.address
        else -> stringResource(R.string.common_untitled)
    }
    val palette = cardPalette(tab.`private`)
    var menuOpen by remember { mutableStateOf(false) }

    Box {
        Card(
            modifier = Modifier.fillMaxWidth(),
            shape = RoundedCornerShape(16.dp),
            colors = CardDefaults.cardColors(containerColor = palette.container, contentColor = palette.content),
            border = if (active) BorderStroke(2.dp, MaterialTheme.colorScheme.primary) else null,
        ) {
            Column(
                modifier = Modifier
                    .semantics { selected = active }
                    .combinedClickable(
                        onLongClickLabel = stringResource(R.string.common_more_options),
                        onLongClick = { menuOpen = true },
                        onClick = onSelect,
                    ),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth().padding(start = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = title,
                            style = MaterialTheme.typography.titleSmall,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        if (host.isNotEmpty() && !tab.isStartPage && host != title) {
                            Text(
                                text = host,
                                style = MaterialTheme.typography.bodySmall,
                                color = palette.secondary,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }
                    IconButton(onClick = onClose) {
                        Icon(
                            imageVector = Icons.Filled.Close,
                            contentDescription = stringResource(R.string.tabs_close_tab, title),
                        )
                    }
                }
                TabPreview(tab = tab, preview = preview, label = title, palette = palette)
            }
        }
        DropdownMenu(expanded = menuOpen, onDismissRequest = { menuOpen = false }) {
            if (canMoveToStart) {
                DropdownMenuItem(
                    text = { Text(stringResource(R.string.tabs_move_to_start)) },
                    onClick = {
                        menuOpen = false
                        onMoveToStart()
                    },
                )
            }
            DropdownMenuItem(
                text = { Text(stringResource(R.string.common_close)) },
                onClick = {
                    menuOpen = false
                    onClose()
                },
            )
        }
    }
}

/** The picture of the page, or a placeholder: a plus for the start page, the first letter of the title otherwise. */
@Composable
private fun TabPreview(tab: MobileTab, preview: Bitmap?, label: String, palette: SwitcherCardPalette) {
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .aspectRatio(PREVIEW_RATIO)
            .background(palette.placeholder)
            .clearAndSetSemantics { },
        contentAlignment = Alignment.Center,
    ) {
        when {
            tab.isStartPage -> Icon(
                imageVector = Icons.Filled.Add,
                contentDescription = null,
                tint = palette.secondary,
                modifier = Modifier.size(32.dp),
            )
            preview != null -> {
                val image = remember(preview) { preview.asImageBitmap() }
                Image(
                    bitmap = image,
                    contentDescription = null,
                    contentScale = ContentScale.Crop,
                    alignment = Alignment.TopCenter,
                    modifier = Modifier.fillMaxSize(),
                )
            }
            else -> Text(
                text = firstLetter(label),
                style = MaterialTheme.typography.displaySmall,
                color = palette.secondary,
            )
        }
    }
}

/** The first letter or digit of a text, upper case; empty when it has none. */
private fun firstLetter(text: String): String {
    val letter = text.firstOrNull { it.isLetterOrDigit() } ?: return ""
    return letter.uppercaseChar().toString()
}
