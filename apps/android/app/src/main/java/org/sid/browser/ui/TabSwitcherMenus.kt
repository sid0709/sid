package org.sid.browser.ui

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.MutableFloatState
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.util.VelocityTracker
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import kotlin.math.roundToInt

/**
 * A popover (`.pop`) that opens from [anchor] (a rectangle in this layer's own coordinates): under it, centred on it,
 * 12 dp from the screen's sides, and above it when there is no room below. It grows from the anchor with a small
 * spring. A touch outside it closes it at once. It stays composed until the closing animation is over.
 */
@Composable
internal fun SwitcherPop(
    open: Boolean,
    anchor: Rect,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier,
    content: @Composable ColumnScope.() -> Unit,
) {
    val grow = remember { Animatable(0f) }
    val fade = remember { Animatable(0f) }
    LaunchedEffect(open) {
        launch { grow.animateTo(if (open) 1f else 0f, tween(300, easing = SwitcherSpring)) }
        fade.animateTo(if (open) 1f else 0f, tween(160, easing = SwitcherPlainEase))
    }
    // Read through a derived state, so that the animation does not recompose the menu on every frame.
    val moving by remember { derivedStateOf { grow.value != 0f || fade.value != 0f } }
    if (!open && !moving) return
    // The design's `--shadow` is one soft shadow and a hairline ring, a little different in the dark looks.
    val shadow = if (sid.dark) Color(0, 0, 0, 128) else Color(10, 20, 40, 41)
    val ring = if (sid.dark) Color(255, 255, 255, 18) else Color(14, 22, 36, 15)
    Layout(
        content = {
            Column(
                modifier = Modifier
                    .widthIn(min = 216.dp)
                    .width(IntrinsicSize.Max)
                    .switcherShadow(shadow, blur = 30.dp, dy = 10.dp, radius = 20.dp)
                    .switcherRing(ring, 1.dp, 20.dp)
                    .clip(RoundedCornerShape(20.dp))
                    .background(sid.sheet)
                    .pointerInput(Unit) { detectTapGestures { } }
                    .padding(6.dp),
                content = content,
            )
        },
        modifier = modifier
            .fillMaxSize()
            .then(if (open) Modifier.pointerInput(Unit) { detectTapGestures(onPress = { onDismiss() }) } else Modifier),
    ) { measurables, constraints ->
        val margin = 12.dp.roundToPx()
        val gap = 10.dp.roundToPx()
        val popup = measurables.first().measure(
            Constraints(
                maxWidth = (constraints.maxWidth - 2 * margin).coerceAtLeast(0),
                maxHeight = (constraints.maxHeight - 2 * margin).coerceAtLeast(0),
            ),
        )
        val fitsBelow = anchor.bottom + gap + popup.height <= constraints.maxHeight - margin
        val fitsAbove = anchor.top - gap - popup.height >= margin
        val below = fitsBelow || !fitsAbove
        val widest = (constraints.maxWidth - margin - popup.width).coerceAtLeast(margin)
        val x = (anchor.center.x - popup.width / 2f).roundToInt().coerceIn(margin, widest)
        val y = (if (below) anchor.bottom + gap else anchor.top - gap - popup.height).roundToInt()
        layout(constraints.maxWidth, constraints.maxHeight) {
            popup.placeWithLayer(x, y) {
                val scale = .86f + .14f * grow.value
                scaleX = scale
                scaleY = scale
                alpha = fade.value
                // The shadow reaches past the menu, so the menu is not drawn into a buffer of its own size while it fades.
                compositingStrategy = CompositingStrategy.ModulateAlpha
                transformOrigin = TransformOrigin((anchor.center.x - x) / popup.width, if (below) 0f else 1f)
            }
        }
    }
}

/** One row of a popover (`.pi`): an icon, a label, and perhaps a small count at the end. A dimmed row does nothing. */
@Composable
internal fun SwitcherPopItem(
    label: String,
    icon: String,
    onClick: () -> Unit,
    enabled: Boolean = true,
    danger: Boolean = false,
    count: String? = null,
) {
    val source = remember { MutableInteractionSource() }
    val down by source.collectIsPressedAsState()
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 46.dp)
            .alpha(if (enabled) 1f else .4f)
            .clip(RoundedCornerShape(13.dp))
            .background(if (down && enabled) sid.wash else Color.Transparent)
            .clickable(interactionSource = source, indication = null, enabled = enabled, role = Role.Button, onClick = onClick)
            .padding(horizontal = 12.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        SidIcon(icon, size = 20.dp, tint = if (danger) sid.danger else sid.muted)
        SwitcherText(label, switcherStyle(if (danger) sid.danger else sid.ink, 15f, 560), Modifier.weight(1f), maxLines = 1)
        if (count != null) {
            SwitcherText(count, switcherStyle(sid.muted, 12.5f), Modifier.padding(start = 8.dp), maxLines = 1)
        }
    }
}

/** A small heading inside a popover (`.pop-h`). */
@Composable
internal fun SwitcherPopHeading(text: String) {
    SwitcherText(
        text = text,
        style = switcherStyle(sid.muted, 12f, 700),
        modifier = Modifier.padding(start = 12.dp, end = 12.dp, top = 8.dp, bottom = 4.dp).semantics { heading() },
        maxLines = 1,
    )
}

/** A hairline between groups of a popover (`.pop hr`). */
@Composable
internal fun SwitcherPopRule() {
    Box(Modifier.padding(horizontal = 8.dp, vertical = 4.dp).fillMaxWidth().height(1.dp).background(sid.line))
}

/**
 * A question that rises from the bottom (`.sheet` as `confirmSheet` fills it): a dim scrim, a title, a message and two
 * buttons, the first one in the danger colour. A touch on the scrim, or a pull of the handle past about a quarter of
 * the sheet, closes it. [bottom] is the system bar under it, at least 8 dp.
 */
@Composable
internal fun SwitcherConfirmSheet(
    open: Boolean,
    title: String,
    message: String,
    confirm: String,
    cancel: String,
    bottom: Dp,
    onConfirm: () -> Unit,
    onDismiss: () -> Unit,
) {
    val slide = remember { Animatable(0f) }
    val dim = remember { Animatable(0f) }
    val drag = remember { mutableFloatStateOf(0f) }
    val height = remember { mutableFloatStateOf(1f) }
    LaunchedEffect(open) {
        if (open) drag.floatValue = 0f
        launch { dim.animateTo(if (open) 1f else 0f, tween(300, easing = SwitcherPlainEase)) }
        slide.animateTo(if (open) 1f else 0f, tween(420, easing = SwitcherEase))
    }
    val moving by remember { derivedStateOf { slide.value != 0f || dim.value != 0f } }
    if (!open && !moving) return
    Box(Modifier.fillMaxSize()) {
        Box(
            Modifier
                .fillMaxSize()
                .graphicsLayer { alpha = dim.value * (1f - (drag.floatValue / height.floatValue).coerceIn(0f, 1f)) }
                .background(sid.scrim)
                .then(if (open) Modifier.pointerInput(Unit) { detectTapGestures { onDismiss() } } else Modifier),
        )
        Column(
            Modifier
                .align(Alignment.BottomCenter)
                .widthIn(max = 720.dp)
                .fillMaxWidth()
                .onSizeChanged { height.floatValue = it.height.toFloat().coerceAtLeast(1f) }
                .graphicsLayer { translationY = (1f - slide.value) * size.height * 1.04f + drag.floatValue }
                .switcherShadow(Color.Black.copy(alpha = .22f), blur = 44.dp, dy = (-12).dp, radius = 28.dp)
                .clip(RoundedCornerShape(topStart = 28.dp, topEnd = 28.dp))
                .background(sid.sheet)
                .pointerInput(Unit) { detectTapGestures { } },
        ) {
            SwitcherGrab(drag = drag, height = height, onDismiss = onDismiss)
            Column(Modifier.padding(start = 16.dp, end = 16.dp, bottom = bottom + 20.dp)) {
                Column(Modifier.padding(start = 4.dp, end = 4.dp, top = 4.dp, bottom = 6.dp)) {
                    SwitcherText(title, switcherStyle(sid.ink, 20f, 700, spacing = -.02f))
                    Spacer(Modifier.height(6.dp))
                    SwitcherText(message, switcherStyle(sid.muted, 14f, line = 1.55f))
                }
                Spacer(Modifier.height(16.dp))
                SwitcherSheetButton(confirm, sid.danger, onConfirm)
                Spacer(Modifier.height(10.dp))
                SwitcherSheetButton(cancel, sid.ink, onDismiss)
            }
        }
    }
}

/** The handle of a sheet (`.sheet-grab`): pulling it down moves the sheet and the scrim with it. */
@Composable
private fun SwitcherGrab(drag: MutableFloatState, height: MutableFloatState, onDismiss: () -> Unit) {
    val scope = rememberCoroutineScope()
    val density = LocalDensity.current.density
    val back: suspend () -> Unit = {
        animate(drag.floatValue, 0f, animationSpec = tween(420, easing = SwitcherEase)) { value, _ -> drag.floatValue = value }
    }
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .height(28.dp)
            .pointerInput(Unit) {
                val tracker = VelocityTracker()
                var total = 0f
                detectVerticalDragGestures(
                    onDragStart = {
                        tracker.resetTracking()
                        total = 0f
                    },
                    onVerticalDrag = { change, amount ->
                        change.consume()
                        total += amount
                        // The handle moves with the sheet, so the speed is taken from how far the finger went in all.
                        tracker.addPosition(change.uptimeMillis, Offset(0f, total))
                        drag.floatValue = (drag.floatValue + amount).coerceAtLeast(0f)
                    },
                    onDragEnd = {
                        val far = drag.floatValue > height.floatValue * .28f || tracker.calculateVelocity().y > 600f * density
                        if (far) onDismiss() else scope.launch { back() }
                    },
                    onDragCancel = { scope.launch { back() } },
                )
            },
        contentAlignment = Alignment.Center,
    ) {
        Box(Modifier.size(width = 40.dp, height = 5.dp).clip(RoundedCornerShape(3.dp)).background(sid.muted.copy(alpha = .5f)))
    }
}

/** A button of a sheet (`.btn`): 50 high, on the wash colour, a little darker while pressed. */
@Composable
private fun SwitcherSheetButton(label: String, color: Color, onClick: () -> Unit) {
    val source = remember { MutableInteractionSource() }
    val down by source.collectIsPressedAsState()
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .height(50.dp)
            .clip(RoundedCornerShape(15.dp))
            .background(sid.wash)
            .drawWithContent {
                drawContent()
                if (down) drawRect(Color.Black.copy(alpha = .06f))
            }
            .clickable(interactionSource = source, indication = null, role = Role.Button, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) { SwitcherText(label, switcherStyle(color, 14f, 700), maxLines = 1) }
}
