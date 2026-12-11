package org.sid.browser.ui.library

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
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
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Popup
import androidx.compose.ui.window.PopupPositionProvider
import androidx.compose.ui.window.PopupProperties
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch
import org.sid.browser.ui.SidIcon
import org.sid.browser.ui.sid

/** The empty margin round a popover that its shadow is drawn in: a window cannot draw outside itself. */
private val SHADOW_ROOM = 24.dp

/** How near to the sides of the screen a popover may come, and how far from its anchor it stands (the design's 12 and 10). */
private val SIDE_MARGIN = 12.dp
private val ANCHOR_GAP = 10.dp

private val POPOVER_SHAPE = RoundedCornerShape(20.dp)

/**
 * Puts a popover under the middle of its anchor, or above it when the screen has no room below, and keeps it off the
 * sides of the screen. [originX] and [originY] tell where it grows from: the point of the anchor it came out of.
 */
private class PopoverPosition(density: Density) : PopupPositionProvider {
    private val room = with(density) { SHADOW_ROOM.roundToPx() }
    private val margin = with(density) { SIDE_MARGIN.roundToPx() }
    private val gap = with(density) { ANCHOR_GAP.roundToPx() }

    var originX = 1f
        private set
    var originY = 0f
        private set

    override fun calculatePosition(
        anchorBounds: IntRect,
        windowSize: IntSize,
        layoutDirection: LayoutDirection,
        popupContentSize: IntSize,
    ): IntOffset {
        val cardWidth = popupContentSize.width - 2 * room
        val cardHeight = popupContentSize.height - 2 * room
        val middle = anchorBounds.left + anchorBounds.width / 2
        val left = (middle - cardWidth / 2).coerceIn(margin, maxOf(margin, windowSize.width - margin - cardWidth))
        val below = windowSize.height - margin - (anchorBounds.bottom + gap) >= cardHeight
        val top = if (below) anchorBounds.bottom + gap else maxOf(margin, anchorBounds.top - gap - cardHeight)
        originX = ((middle - left).toFloat() / cardWidth).coerceIn(0f, 1f)
        originY = if (below) 0f else 1f
        return IntOffset(left - room, top - room)
    }
}

/**
 * A small menu that pops out of the thing that opened it (the design's `.pop`): rounded, on the sheet colour, growing
 * from 86% with a little overshoot. Put it next to its anchor; [content] holds [PopItem]s.
 */
@Composable
internal fun Popover(open: Boolean, onDismiss: () -> Unit, content: @Composable ColumnScope.() -> Unit) {
    val fade = remember { Animatable(0f) }
    val grow = remember { Animatable(0f) }
    val present = rememberPresent(open) { opening ->
        coroutineScope {
            launch { fade.animateTo(if (opening) 1f else 0f, tween(160, easing = CSS_EASE)) }
            launch { grow.animateTo(if (opening) 1f else 0f, tween(300, easing = SPRING)) }
        }
    }
    if (!present) return

    val density = LocalDensity.current
    val position = remember(density) { PopoverPosition(density) }
    val widest = LocalConfiguration.current.screenWidthDp.dp - SIDE_MARGIN * 2
    val ring = if (sid.dark) Color.White.copy(alpha = 0.07f) else Color(0xFF0E1624).copy(alpha = 0.06f)
    val cast = if (sid.dark) Color.Black.copy(alpha = 0.5f) else Color(0xFF0A1428).copy(alpha = 0.16f)
    Popup(
        popupPositionProvider = position,
        onDismissRequest = onDismiss,
        properties = PopupProperties(focusable = true, clippingEnabled = false),
    ) {
        Box(Modifier.padding(SHADOW_ROOM)) {
            Column(
                Modifier
                    .graphicsLayer {
                        alpha = fade.value
                        val scale = 0.86f + 0.14f * grow.value
                        scaleX = scale
                        scaleY = scale
                        transformOrigin = TransformOrigin(position.originX, position.originY)
                    }
                    .shadow(12.dp, POPOVER_SHAPE, ambientColor = cast, spotColor = cast)
                    .clip(POPOVER_SHAPE)
                    .background(sid.sheet)
                    .border(1.dp, ring, POPOVER_SHAPE)
                    .widthIn(min = 216.dp, max = widest)
                    .padding(6.dp)
                    // The lines fill the card, so the card must first be as wide as its widest line.
                    .width(IntrinsicSize.Max),
                content = content,
            )
        }
    }
}

/**
 * One line of a [Popover] (the design's `.pi`): an icon, the [label], and a small [detail] at the end. [danger] makes
 * it red.
 */
@Composable
internal fun PopItem(
    icon: String,
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    danger: Boolean = false,
    enabled: Boolean = true,
    detail: String? = null,
) {
    val ink = if (danger) sid.danger else sid.ink
    Row(
        modifier
            .fillMaxWidth()
            .alpha(if (enabled) 1f else 0.4f)
            .heightIn(min = 46.dp)
            .tappable(Color.Transparent, sid.wash, RoundedCornerShape(13.dp), enabled = enabled, onClick = onClick)
            .padding(horizontal = 12.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        SidIcon(icon, size = 20.dp, tint = if (danger) sid.danger else sid.muted)
        LibText(label, 15f, Modifier.weight(1f), color = ink, weight = 560)
        if (detail != null) LibText(detail, 12.5f, Modifier.padding(start = 8.dp), color = sid.muted)
    }
}

/** A thin line between groups of [PopItem]s (the design's `hr` in a popover). */
@Composable
internal fun PopDivider() {
    Box(Modifier.padding(horizontal = 8.dp, vertical = 4.dp).fillMaxWidth().height(1.dp).background(sid.line))
}
