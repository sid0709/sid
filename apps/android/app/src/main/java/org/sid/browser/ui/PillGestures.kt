package org.sid.browser.ui

import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.waitForUpOrCancellation
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.PointerInputChange
import androidx.compose.ui.input.pointer.changedToUp
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.util.VelocityTracker
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.withTimeoutOrNull
import kotlin.math.abs

/** What a touch on the address pill has turned into so far. */
private enum class Touch { Pending, Tap, Moved, Lost }

/** How long a touch stays still before it is a long press. */
private const val LONG_PRESS_MS = 520L

/**
 * The gestures of the closed address pill: a tap opens it for typing, a long press offers the address menu,
 * a swipe sideways moves between tabs (the page follows the finger), a swipe up opens the tab switcher.
 */
@Composable
internal fun rememberPillGestures(
    onTap: () -> Unit,
    onLongPress: () -> Unit,
    onSideways: (Float) -> Unit,
    onSidewaysEnd: (dx: Float, velocityX: Float, cancelled: Boolean) -> Unit,
    onUp: () -> Unit,
): Modifier {
    val tap by rememberUpdatedState(onTap)
    val long by rememberUpdatedState(onLongPress)
    val sideways by rememberUpdatedState(onSideways)
    val sidewaysEnd by rememberUpdatedState(onSidewaysEnd)
    val up by rememberUpdatedState(onUp)
    return Modifier.pointerInput(Unit) {
        val slop = viewConfiguration.touchSlop
        val upDistance = 38.dp.toPx()
        val upSpeed = 450.dp.toPx()
        awaitEachGesture {
            val down = awaitFirstDown()
            val tracker = VelocityTracker()
            tracker.addPosition(down.uptimeMillis, down.position)
            var total = Offset.Zero
            val first = withTimeoutOrNull(LONG_PRESS_MS) {
                var touch = Touch.Pending
                while (touch == Touch.Pending) {
                    val change: PointerInputChange = awaitPointerEvent().changes.firstOrNull { it.id == down.id }
                        ?: return@withTimeoutOrNull Touch.Lost
                    if (change.changedToUp()) {
                        change.consume()
                        touch = Touch.Tap
                    } else {
                        tracker.addPosition(change.uptimeMillis, change.position)
                        total = change.position - down.position
                        if (total.getDistance() > slop) touch = Touch.Moved
                    }
                }
                touch
            }
            when (first) {
                null -> {
                    long()
                    waitForUpOrCancellation()
                    return@awaitEachGesture
                }
                Touch.Tap -> {
                    tap()
                    return@awaitEachGesture
                }
                Touch.Lost, Touch.Pending -> return@awaitEachGesture
                Touch.Moved -> Unit
            }
            val horizontal = abs(total.x) > abs(total.y)
            if (!horizontal && total.y >= 0f) {
                waitForUpOrCancellation()
                return@awaitEachGesture
            }
            var dx = total.x
            var dy = total.y
            while (true) {
                val change = awaitPointerEvent().changes.firstOrNull { it.id == down.id }
                if (change == null) {
                    if (horizontal) sidewaysEnd(dx, 0f, true)
                    break
                }
                tracker.addPosition(change.uptimeMillis, change.position)
                dx = change.position.x - down.position.x
                dy = change.position.y - down.position.y
                change.consume()
                if (change.changedToUp()) {
                    val velocity = tracker.calculateVelocity()
                    if (horizontal) {
                        sidewaysEnd(dx, velocity.x, false)
                    } else if (dy < -upDistance || velocity.y < -upSpeed) {
                        up()
                    }
                    break
                }
                if (horizontal) sideways(dx)
            }
        }
    }
}
