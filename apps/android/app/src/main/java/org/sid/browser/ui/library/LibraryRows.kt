package org.sid.browser.ui.library

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import org.sid.browser.ui.SidIcon
import org.sid.browser.ui.sid

/**
 * A row of a library list (the design's `.li`): a [lead] tile, the [text] (a title and a line or two under it) and what
 * the row ends with. It is 62 dp high at least and turns to the wash colour while a finger is on it. A row that ends
 * with a button takes less room at its end ([endPadding]) so the button's icon lines up with a plain row's text.
 */
@Composable
internal fun LibraryRow(
    onClick: (() -> Unit)?,
    lead: @Composable () -> Unit,
    modifier: Modifier = Modifier,
    endPadding: Dp = 18.dp,
    trailing: @Composable RowScope.() -> Unit = {},
    text: @Composable ColumnScope.() -> Unit,
) {
    Row(
        modifier
            .fillMaxWidth()
            .heightIn(min = 62.dp)
            .tappable(sid.bg, sid.wash, onClick = onClick)
            .padding(start = 18.dp, top = 8.dp, end = endPadding, bottom = 8.dp),
        horizontalArrangement = Arrangement.spacedBy(13.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        lead()
        Column(Modifier.weight(1f), content = text)
        trailing()
    }
}

/** The title of a row: [lines] lines at the most. */
@Composable
internal fun RowTitle(text: String, lines: Int = 1) = LibText(text, 15.5f, weight = 600, maxLines = lines)

/** A line under a row's title. */
@Composable
internal fun RowSub(text: String) = LibText(text, 12.5f, color = sid.muted)

/** The small word at the end of a row, such as the time of a visit. */
@Composable
internal fun RowMeta(text: String) = LibText(text, 12f, color = sid.muted)

/** The square in front of a row that is not a site: the design's `.fav` on the wash colour, with an [icon] in the accent. */
@Composable
internal fun RowTile(icon: String) {
    Box(Modifier.size(34.dp).clip(RoundedCornerShape(10.dp)).background(sid.wash), contentAlignment = Alignment.Center) {
        SidIcon(icon, tint = sid.accent)
    }
}

/** A round 44 dp button at the end of a row (the design's `.sg-fill`): [icon] in the muted colour, named [label] for screen readers. */
@Composable
internal fun RowButton(icon: String, label: String, onClick: () -> Unit) {
    Box(
        Modifier
            .size(44.dp)
            .tappable(Color.Transparent, sid.pill, CircleShape, onClick = onClick)
            .semantics { contentDescription = label },
        contentAlignment = Alignment.Center,
    ) {
        SidIcon(icon, size = 20.dp, tint = sid.muted)
    }
}

/** A three-dot button that opens a [Popover]; [menu] gets a function that closes it. */
@Composable
internal fun RowMenu(contentDescription: String, menu: @Composable ColumnScope.(close: () -> Unit) -> Unit) {
    var open by remember { mutableStateOf(false) }
    Box {
        RowButton("dots", contentDescription) { open = true }
        Popover(open, onDismiss = { open = false }) { menu { open = false } }
    }
}

/** A day's heading in a list (the design's `.li-h`). */
@Composable
internal fun DayHeading(label: String) {
    LibText(
        label,
        13f,
        Modifier.fillMaxWidth().padding(start = 20.dp, top = 16.dp, end = 20.dp, bottom = 6.dp).semantics { heading() },
        color = sid.muted,
        weight = 700,
    )
}

/** What a list says when it has nothing to show (the design's `.empty`): an [icon], a bold [title] and a [message]. */
@Composable
internal fun LibraryEmpty(icon: String, title: String, message: String?, modifier: Modifier = Modifier) {
    Column(
        modifier.fillMaxWidth().padding(horizontal = 30.dp, vertical = 56.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        SidIcon(icon, size = 42.dp, tint = sid.accent)
        Spacer(Modifier.height(8.dp))
        LibText(title, 16.5f, weight = 700, height = 1.6f, maxLines = Int.MAX_VALUE, align = TextAlign.Center)
        if (message != null) {
            Spacer(Modifier.height(2.dp))
            LibText(message, 14f, color = sid.muted, height = 1.6f, maxLines = Int.MAX_VALUE, align = TextAlign.Center)
        }
    }
}
