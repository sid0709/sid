package org.sid.browser.ui

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.MutableFloatState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Popup
import androidx.compose.ui.window.PopupPositionProvider
import androidx.compose.ui.window.PopupProperties
import kotlin.math.max
import kotlinx.coroutines.launch

/** What a popover leaves around its card inside its window, so the shadow is not cut off. */
private val ShadowRoom = 24.dp

/** The size a popover grows from (the design's `scale(.86)`). */
private const val POP_FROM = 0.86f

/**
 * A popover as the design draws it (`.pop`): a rounded card in the sheet colour that pops out of the button it belongs
 * to, above it (or below, for a bar on top), at least 216 dp wide and 12 dp from the screen's sides. Call it where the
 * button is, so it finds its place there; [content] is the rows.
 */
@Composable
internal fun ChromePopover(
    expanded: Boolean,
    onDismiss: () -> Unit,
    below: Boolean = false,
    content: @Composable ColumnScope.() -> Unit,
) {
    val fade = remember { Animatable(0f) }
    val grow = remember { Animatable(POP_FROM) }
    var shown by remember { mutableStateOf(false) }
    LaunchedEffect(expanded) {
        if (expanded) {
            shown = true
            launch { fade.animateTo(1f, tween(160)) }
            grow.animateTo(1f, tween(300, easing = ChromeSpring))
        } else if (shown) {
            launch { fade.animateTo(0f, tween(160)) }
            grow.animateTo(POP_FROM, tween(300, easing = ChromeSpring))
            shown = false
        }
    }
    if (!shown) return
    val density = LocalDensity.current
    val origin = remember { mutableFloatStateOf(0.5f) }
    val placement = remember(below, density) {
        with(density) { PopoverPlacement(below, 10.dp.roundToPx(), 12.dp.roundToPx(), ShadowRoom.roundToPx(), origin) }
    }
    val shape = RoundedCornerShape(20.dp)
    val widest = LocalConfiguration.current.screenWidthDp.dp - 24.dp
    Popup(
        popupPositionProvider = placement,
        onDismissRequest = onDismiss,
        properties = PopupProperties(focusable = true),
    ) {
        Box(Modifier.padding(ShadowRoom)) {
            Column(
                Modifier
                    .graphicsLayer {
                        scaleX = grow.value
                        scaleY = grow.value
                        alpha = fade.value
                        transformOrigin = TransformOrigin(origin.floatValue, if (below) 0f else 1f)
                    }
                    .chromeShadow(shape, 12.dp)
                    .clip(shape)
                    .background(sid.sheet)
                    .widthIn(min = 216.dp, max = widest)
                    .width(IntrinsicSize.Max)
                    .padding(6.dp),
                content = content,
            )
        }
    }
}

/** Puts a popover's card centred on the button, kept 12 dp from the screen's sides, 10 dp above or below it. */
private class PopoverPlacement(
    private val below: Boolean,
    private val gap: Int,
    private val margin: Int,
    private val room: Int,
    private val origin: MutableFloatState,
) : PopupPositionProvider {
    override fun calculatePosition(
        anchorBounds: IntRect,
        windowSize: IntSize,
        layoutDirection: LayoutDirection,
        popupContentSize: IntSize,
    ): IntOffset {
        val card = popupContentSize.width - 2 * room
        val centre = anchorBounds.left + anchorBounds.width / 2
        val left = (centre - card / 2).coerceIn(margin, max(margin, windowSize.width - margin - card))
        origin.floatValue = if (card > 0) ((centre - left).toFloat() / card).coerceIn(0f, 1f) else 0.5f
        val top = if (below) anchorBounds.bottom + gap - room else anchorBounds.top - gap + room - popupContentSize.height
        return IntOffset(left - room, top)
    }
}

/**
 * A row of a popover (`.pi`): an icon of the design (or [leading]), the words, and a small [detail] at the end. A row
 * that is not [enabled] is dimmed and does nothing.
 */
@Composable
internal fun ChromeMenuItem(
    label: String,
    onClick: () -> Unit,
    icon: String? = null,
    detail: String? = null,
    enabled: Boolean = true,
    leading: (@Composable () -> Unit)? = null,
) {
    val source = remember { MutableInteractionSource() }
    val pressed by source.collectIsPressedAsState()
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 46.dp)
            .graphicsLayer { alpha = if (enabled) 1f else 0.4f }
            .clip(RoundedCornerShape(13.dp))
            .background(if (pressed) sid.wash else Color.Transparent)
            .clickable(interactionSource = source, indication = null, enabled = enabled, role = Role.Button, onClick = onClick)
            .padding(horizontal = 12.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (leading != null) leading() else if (icon != null) SidIcon(icon, size = 20.dp, tint = sid.muted)
        ChromeText(label, 15f, Modifier.weight(1f), weight = 560, maxLines = 1, overflow = TextOverflow.Ellipsis)
        if (detail != null) {
            ChromeText(detail, 12.5f, Modifier.padding(start = 8.dp), color = sid.muted, maxLines = 1)
        }
    }
}

/** The small heading over a popover's rows (`.pop-h`). */
@Composable
internal fun ChromeMenuHeading(text: String) {
    ChromeText(text, 12f, Modifier.padding(start = 12.dp, top = 8.dp, end = 12.dp, bottom = 4.dp), weight = 700, color = sid.muted)
}

/** The hairline between groups of a popover's rows (`hr`). */
@Composable
internal fun ChromeMenuDivider() {
    Box(Modifier.padding(horizontal = 8.dp, vertical = 4.dp).fillMaxWidth().height(1.dp).background(sid.line))
}
