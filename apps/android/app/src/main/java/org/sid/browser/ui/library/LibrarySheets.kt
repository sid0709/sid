package org.sid.browser.ui.library

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import org.sid.browser.R
import org.sid.browser.ui.sid

/** How a [SheetButton] looks: on the wash colour, in the accent colour, or red on the wash colour. */
internal enum class ButtonKind { Plain, Primary, Danger }

/**
 * A sheet's button (the design's `.btn`): 50 dp high, full width, [label] in bold, a little darker while held. A
 * [Primary][ButtonKind.Primary] one is the accent colour, a [Danger][ButtonKind.Danger] one has red text.
 */
@Composable
internal fun SheetButton(label: String, kind: ButtonKind, enabled: Boolean = true, onClick: () -> Unit) {
    val background = if (kind == ButtonKind.Primary) sid.accent else sid.wash
    val ink = when (kind) {
        ButtonKind.Primary -> sid.onAccent
        ButtonKind.Danger -> sid.danger
        ButtonKind.Plain -> sid.ink
    }
    val source = remember { MutableInteractionSource() }
    val held by source.collectIsPressedAsState()
    Box(
        Modifier
            .fillMaxWidth()
            .height(50.dp)
            .alpha(if (enabled) 1f else 0.4f)
            .clip(RoundedCornerShape(15.dp))
            .background(background)
            .clickable(interactionSource = source, indication = null, enabled = enabled, role = Role.Button, onClick = onClick)
            .drawWithContent {
                drawContent()
                // The design's `filter: brightness(.94)`: six parts in a hundred towards black.
                if (held) drawRect(Color.Black.copy(alpha = 0.06f))
            },
        contentAlignment = Alignment.Center,
    ) {
        LibText(label, 14f, color = ink, weight = 700)
    }
}

/** The main button of a sheet with Cancel under it. */
@Composable
internal fun SheetButtons(
    ok: String,
    onOk: () -> Unit,
    onCancel: () -> Unit,
    danger: Boolean = false,
    okEnabled: Boolean = true,
) {
    Column(Modifier.padding(top = 16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        SheetButton(ok, if (danger) ButtonKind.Danger else ButtonKind.Primary, okEnabled, onOk)
        SheetButton(stringResource(R.string.common_cancel), ButtonKind.Plain, onClick = onCancel)
    }
}

/** What a sheet says at its top (the design's `confirmSheet`): the [title] at 20 sp and under it the [message]. */
@Composable
internal fun SheetHeading(title: String, message: String? = null) {
    Column(Modifier.fillMaxWidth().padding(start = 4.dp, top = 4.dp, end = 4.dp, bottom = 6.dp)) {
        LibText(title, 20f, weight = 700, tracking = -0.02f, maxLines = 3)
        if (message != null) {
            Spacer(Modifier.height(6.dp))
            LibText(message, 14f, color = sid.muted, height = 1.55f, maxLines = Int.MAX_VALUE)
        }
    }
}

/** A list of choices on a rounded panel (the design's `.lst`): [labels], the [selected] one checked. */
@Composable
internal fun ChoiceList(labels: List<String>, selected: Int, onSelect: (Int) -> Unit) {
    Column(Modifier.padding(top = 14.dp).fillMaxWidth().clip(RoundedCornerShape(18.dp)).background(sid.wash)) {
        labels.forEachIndexed { index, label ->
            if (index > 0) Box(Modifier.padding(start = 16.dp).fillMaxWidth().height(1.dp).background(sid.line))
            LibraryRadioRow(label, index == selected) { onSelect(index) }
        }
    }
}

/**
 * Asks before something is done (the design's `confirmSheet`): the [title], a [message], the button [ok] (red when
 * [danger]) and Cancel. [onOk] runs as the sheet slides away.
 */
internal fun LibraryOverlays.confirm(title: String, message: String?, ok: String, danger: Boolean = true, onOk: () -> Unit) {
    open(
        LibrarySheet(title) { close ->
            SheetHeading(title, message)
            SheetButtons(ok = ok, danger = danger, onOk = {
                close()
                onOk()
            }, onCancel = close)
        },
    )
}
