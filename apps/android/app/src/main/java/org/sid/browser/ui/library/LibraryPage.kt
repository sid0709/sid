package org.sid.browser.ui.library

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import org.sid.browser.R
import org.sid.browser.ui.Overlay
import org.sid.browser.ui.SidIcon
import org.sid.browser.ui.sid

/** Widest a page gets: on a tablet the list stays a readable column in the middle. */
private val PAGE_MAX_WIDTH = 720.dp

/**
 * A page of the library (the design's `.lib`): the [title] and the close button, the tab bar, a search field when there
 * is a [search], and the list in [content]. [actions] are extra round buttons before the close button. Sheets and toasts
 * of [overlays] are drawn over all of it. The page is cut to the safe area of the screen on three sides; the list reaches
 * the bottom and keeps its own room under its last row. The toast is drawn over the sheet, as in the design.
 */
@Composable
internal fun LibraryPage(
    section: Overlay,
    title: String,
    onSwitch: (Overlay) -> Unit,
    onClose: () -> Unit,
    overlays: LibraryOverlays,
    modifier: Modifier = Modifier,
    actions: @Composable RowScope.() -> Unit = {},
    search: LibrarySearch? = null,
    content: @Composable ColumnScope.() -> Unit,
) {
    Box(modifier.fillMaxSize(), contentAlignment = Alignment.TopCenter) {
        Column(
            Modifier
                .widthIn(max = PAGE_MAX_WIDTH)
                .fillMaxSize()
                .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal + WindowInsetsSides.Top))
                .windowInsetsPadding(WindowInsets.ime),
        ) {
            LibraryHeader(title, actions, onClose)
            LibraryTabs(section, onSwitch)
            if (search != null) LibrarySearchBar(search, Modifier.padding(start = 16.dp, top = 4.dp, end = 16.dp, bottom = 6.dp))
            Column(Modifier.weight(1f).fillMaxWidth(), content = content)
        }
        SheetHost(overlays)
        ToastHost(overlays)
    }
}

/** The top of a page (the design's `.ov-head`): the title at 28 sp, [actions], and the close button. */
@Composable
private fun LibraryHeader(title: String, actions: @Composable RowScope.() -> Unit, onClose: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().padding(start = 20.dp, top = 14.dp, end = 14.dp, bottom = 6.dp),
        horizontalArrangement = Arrangement.spacedBy(10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        LibText(title, 28f, Modifier.weight(1f).semantics { heading() }, weight = 760, tracking = -0.025f)
        actions()
        HeaderButton("x", stringResource(R.string.common_close), onClick = onClose)
    }
}

/** A round 44 dp button of a page's header (the design's `.ic-btn`): an [icon] on the wash colour, named [label] for screen readers. */
@Composable
internal fun HeaderButton(icon: String, label: String, enabled: Boolean = true, onClick: () -> Unit) {
    Box(
        Modifier
            .size(44.dp)
            .alpha(if (enabled) 1f else 0.4f)
            .tappable(sid.wash, sid.pill, CircleShape, enabled = enabled, onClick = onClick)
            .semantics { contentDescription = label },
        contentAlignment = Alignment.Center,
    ) {
        SidIcon(icon)
    }
}
