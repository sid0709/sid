package org.sid.browser.ui

import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.systemGestureExclusion
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.ArrowForward
import androidx.compose.material.icons.filled.Add
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.util.VelocityTracker
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import org.sid.browser.BrowserStore
import org.sid.browser.R
import uniffi.sid_mobile.MobileTab
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min

/** What is moving the page sideways. */
internal enum class SwipeKind { None, Tabs, Edge }

/**
 * The page following a finger: along the address pill to the next or previous tab (past the last one it is a new
 * tab), or from a screen edge to the page before or after it in the tab's history.
 */
internal class SwipeState(private val store: BrowserStore, private val scope: CoroutineScope) {
    /** How far the page is moved, in pixels; negative is to the left. */
    var x by mutableFloatStateOf(0f)
        private set
    var kind by mutableStateOf(SwipeKind.None)
        private set
    var edgeForward by mutableStateOf(false)
        private set
    var width = 1f
    var density = 1f
    private var job: Job? = null

    private val index: Int get() = store.state.tabs.indexOfFirst { tab -> tab.id == store.state.active?.id }
    val previous: MobileTab? get() = store.state.tabs.getOrNull(index - 1)
    val next: MobileTab? get() = store.state.tabs.getOrNull(index + 1)

    fun dragTabs(dx: Float) {
        job?.cancel()
        kind = SwipeKind.Tabs
        x = (if (dx < 0f || previous != null) dx else min(40f * density, dx * 0.25f)).coerceIn(-width, width)
    }

    fun endTabs(dx: Float, velocityX: Float, cancelled: Boolean) {
        val toward = if (dx < 0f) 1 else -1
        val possible = toward > 0 || previous != null
        val fast = abs(velocityX) > 600f * density && (velocityX < 0f) == (dx < 0f)
        val go = !cancelled && possible && (abs(dx) > width * 0.3f || fast)
        settle(if (go) -toward * width else 0f) {
            if (go) {
                if (toward > 0) {
                    val target = next
                    if (target != null) store.selectTab(target.id) else store.openTab()
                } else {
                    previous?.let { target -> store.selectTab(target.id) }
                }
            }
        }
    }

    fun dragEdge(distance: Float, forward: Boolean) {
        job?.cancel()
        kind = SwipeKind.Edge
        edgeForward = forward
        x = (if (forward) -distance else distance).coerceIn(-width, width)
    }

    /** [distance] and [velocity] are positive towards the middle of the screen. */
    fun endEdge(distance: Float, velocity: Float, forward: Boolean, cancelled: Boolean) {
        val go = !cancelled && (distance > width * 0.36f || velocity > 500f * density)
        settle(if (go) (if (forward) -width else width) else 0f) {
            if (go) {
                if (forward) store.goForward() else store.goBack()
            }
        }
    }

    private fun settle(target: Float, done: () -> Unit) {
        job?.cancel()
        job = scope.launch {
            animate(x, target, animationSpec = tween(if (target == 0f) 300 else 240, easing = FastOutSlowInEasing)) { value, _ ->
                x = value
            }
            done()
            x = 0f
            kind = SwipeKind.None
        }
    }
}

/** The page, moved by [state]; beside it the tab it is moving to, or under it what going back or forward reveals. */
@Composable
internal fun SwipeLayer(
    state: SwipeState,
    store: BrowserStore,
    canGoBack: Boolean,
    canGoForward: Boolean,
    edgesEnabled: Boolean,
    content: @Composable () -> Unit,
) {
    state.density = LocalDensity.current.density
    Box(Modifier.fillMaxSize().onSizeChanged { size -> state.width = max(1f, size.width.toFloat()) }) {
        if (state.kind == SwipeKind.Tabs && state.x != 0f) {
            val ahead = state.x < 0f
            val tab = if (ahead) state.next else state.previous
            NeighborPage(
                tab = tab,
                bitmap = tab?.let { shown -> store.previews[shown.id] },
                offset = { state.x + if (state.x < 0f) state.width else -state.width },
                showNew = ahead && tab == null,
            )
        }
        if (state.kind == SwipeKind.Edge) EdgeBackdrop(state)
        Box(Modifier.fillMaxSize().graphicsLayer { translationX = state.x }) { content() }
        if (edgesEnabled && canGoBack) EdgeStrip(state, forward = false)
        if (edgesEnabled && canGoForward) EdgeStrip(state, forward = true)
    }
}

/** The tab on the other side: its small picture, or its name, or the "new tab" it would become. */
@Composable
private fun NeighborPage(tab: MobileTab?, bitmap: android.graphics.Bitmap?, offset: () -> Float, showNew: Boolean) {
    Box(
        Modifier
            .fillMaxSize()
            .graphicsLayer { translationX = offset() }
            .background(MaterialTheme.colorScheme.background),
        contentAlignment = Alignment.Center,
    ) {
        when {
            showNew -> {
                Icon(Icons.Filled.Add, contentDescription = null, tint = MaterialTheme.colorScheme.primary, modifier = Modifier.size(40.dp))
            }
            bitmap != null -> Image(
                bitmap = bitmap.asImageBitmap(),
                contentDescription = null,
                modifier = Modifier.fillMaxSize(),
                contentScale = ContentScale.Crop,
                alignment = Alignment.TopCenter,
            )
            tab != null -> Text(
                text = tabLabel(tab),
                style = MaterialTheme.typography.titleMedium,
                fontWeight = FontWeight.SemiBold,
                fontSize = 18.sp,
            )
        }
    }
}

/** What shows from under the page while it slides for back or forward: a dim ground and an arrow. */
@Composable
private fun EdgeBackdrop(state: SwipeState) {
    Box(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.surfaceVariant)) {
        val progress = { (abs(state.x) / (state.width * 0.36f)).coerceIn(0f, 1f) }
        Box(
            Modifier
                .align(if (state.edgeForward) Alignment.CenterEnd else Alignment.CenterStart)
                .padding(horizontal = 16.dp)
                .size(44.dp)
                .graphicsLayer {
                    alpha = progress()
                    scaleX = 0.55f + 0.45f * progress()
                    scaleY = 0.55f + 0.45f * progress()
                }
                .background(MaterialTheme.colorScheme.primary, CircleShape),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                imageVector = if (state.edgeForward) Icons.AutoMirrored.Filled.ArrowForward else Icons.AutoMirrored.Filled.ArrowBack,
                contentDescription = null,
                tint = MaterialTheme.colorScheme.onPrimary,
            )
        }
    }
}

/** A strip along one screen edge: dragging it towards the middle goes back or forward with the page following. */
@Composable
private fun BoxScope.EdgeStrip(state: SwipeState, forward: Boolean) {
    Box(
        Modifier
            .align(if (forward) Alignment.CenterEnd else Alignment.CenterStart)
            .width(24.dp)
            .height(200.dp)
            .systemGestureExclusion()
            .pointerInput(forward) {
                val tracker = VelocityTracker()
                var total = 0f
                detectHorizontalDragGestures(
                    onDragStart = {
                        total = 0f
                        tracker.resetTracking()
                    },
                    onHorizontalDrag = { change, delta ->
                        change.consume()
                        tracker.addPosition(change.uptimeMillis, change.position)
                        total += delta
                        state.dragEdge(max(0f, if (forward) -total else total), forward)
                    },
                    onDragEnd = {
                        val velocity = tracker.calculateVelocity().x
                        state.endEdge(max(0f, if (forward) -total else total), if (forward) -velocity else velocity, forward, false)
                    },
                    onDragCancel = { state.endEdge(0f, 0f, forward, true) },
                )
            },
    )
}

/** The words of the new-tab side of a swipe past the last tab. */
@Composable
internal fun swipeNewTabLabel(): String = stringResource(R.string.chrome_swipe_new_tab)
