package org.sid.browser.ui.library

import androidx.compose.animation.core.animate
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.dp
import kotlin.math.roundToInt
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import org.sid.browser.ui.SidIcon
import org.sid.browser.ui.sid

/** How far a row must be pulled to count as thrown away, in dp (the design's 110 px). */
private const val THROW_DISTANCE = 110

/** How quick a flick must be to throw a row away, in dp per second (the design's 0.6 px per ms). */
private const val THROW_SPEED = 600

/** How long to wait, once a row is thrown, for the list to drop it before taking it back. */
private const val DROP_WAIT_MS = 150L

/**
 * A row that is thrown away by pulling it to the left (the design's `.li-wrap` and `.li-act`): a red strip with a bin
 * shows under it. Pulled far enough or flicked, it slides out, shrinks to nothing and [onThrown] is called; let go
 * sooner and it springs back. [identity] says which row this is, so a row that takes over this place in the list does
 * not start out thrown. With [enabled] false it stays where it is.
 */
@Composable
internal fun SwipeRow(
    identity: Any,
    onThrown: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    content: @Composable () -> Unit,
) {
    var slide by remember(identity) { mutableFloatStateOf(0f) }
    var kept by remember(identity) { mutableFloatStateOf(1f) }
    var width by remember { mutableFloatStateOf(0f) }
    val density = LocalDensity.current
    val scope = rememberCoroutineScope()
    val thrown = rememberUpdatedState(onThrown)
    val settling = remember { arrayOfNulls<Job>(1) }

    Box(
        modifier
            .layout { measurable, constraints ->
                val placeable = measurable.measure(constraints)
                layout(placeable.width, (placeable.height * kept).roundToInt()) { placeable.place(0, 0) }
            }
            .clipToBounds()
            .onSizeChanged { width = it.width.toFloat() }
            .draggable(
                state = rememberDraggableState { delta -> slide = (slide + delta).coerceAtMost(0f) },
                orientation = Orientation.Horizontal,
                enabled = enabled,
                onDragStarted = { settling[0]?.cancel() },
                onDragStopped = { velocity ->
                    val far = -slide > with(density) { THROW_DISTANCE.dp.toPx() } ||
                        velocity < -with(density) { THROW_SPEED.dp.toPx() }
                    settling[0] = scope.launch {
                        if (far) {
                            animate(slide, -width, animationSpec = tween(200, easing = EASE)) { value, _ -> slide = value }
                            animate(1f, 0f, animationSpec = tween(200, easing = EASE)) { value, _ -> kept = value }
                            thrown.value()
                            // A row the list dropped leaves the screen, and this wait with it. One still here was not removed.
                            delay(DROP_WAIT_MS)
                            slide = 0f
                            kept = 1f
                        } else {
                            animate(slide, 0f, animationSpec = tween(280, easing = SPRING)) { value, _ -> slide = value }
                        }
                    }
                },
            ),
    ) {
        Box(
            Modifier.matchParentSize().graphicsLayer { alpha = if (slide < 0f) 1f else 0f },
            contentAlignment = Alignment.CenterEnd,
        ) {
            Box(Modifier.width(100.dp).fillMaxHeight().background(sid.danger), contentAlignment = Alignment.Center) {
                SidIcon("trash", size = 22.dp, tint = sid.paper)
            }
        }
        Box(Modifier.graphicsLayer { translationX = slide }) { content() }
    }
}
