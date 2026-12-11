package org.sid.browser.ui.library

import androidx.annotation.StringRes
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import org.sid.browser.R
import org.sid.browser.ui.Overlay
import org.sid.browser.ui.SidIcon
import org.sid.browser.ui.sid

private class LibraryTab(val section: Overlay, val icon: String, @param:StringRes val label: Int)

/** The four lists of the library, in the order of the design's `LIB_TABS`. */
private val TABS = listOf(
    LibraryTab(Overlay.Bookmarks, "bm", R.string.library_bookmarks_title),
    LibraryTab(Overlay.History, "clock", R.string.library_history_title),
    LibraryTab(Overlay.ReadingList, "book", R.string.library_reading_title),
    LibraryTab(Overlay.Downloads, "download", R.string.library_downloads_title),
)

/** The bar that switches between the lists of the library (the design's `.lib-tabs`): an icon over a label, the open one on the wash colour. */
@Composable
internal fun LibraryTabs(current: Overlay, onSelect: (Overlay) -> Unit) {
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 6.dp),
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        TABS.forEach { tab ->
            TabButton(tab, tab.section == current, Modifier.weight(1f)) { onSelect(tab.section) }
        }
    }
}

@Composable
private fun TabButton(tab: LibraryTab, selected: Boolean, modifier: Modifier, onClick: () -> Unit) {
    val background by animateColorAsState(
        if (selected) sid.wash else sid.wash.copy(alpha = 0f),
        tween(200, easing = CSS_EASE),
        label = "tab background",
    )
    val ink by animateColorAsState(if (selected) sid.accent else sid.muted, tween(200, easing = CSS_EASE), label = "tab ink")
    Column(
        modifier
            .height(58.dp)
            .clip(RoundedCornerShape(16.dp))
            .background(background)
            .selectable(
                selected = selected,
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
                role = Role.Tab,
                onClick = onClick,
            ),
        verticalArrangement = Arrangement.spacedBy(3.dp, Alignment.CenterVertically),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        SidIcon(tab.icon, size = 22.dp, tint = ink)
        LibText(stringResource(tab.label), 11.5f, Modifier.padding(horizontal = 4.dp), color = ink, weight = 640, align = TextAlign.Center)
    }
}
