package org.sid.browser.ui

import android.graphics.Bitmap
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.Easing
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
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.util.VelocityTracker
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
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

/** The design's easing for a page that goes on to the next or previous page: quick off the finger, then settles. */
private val GoEase = CubicBezierEasing(0.3f, 0.7f, 0.4f, 1f)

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
        settle(if (go) -toward * width else 0f, 300, ChromeEase) {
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
        val target = if (go) (if (forward) -width else width) else 0f
        settle(target, if (go) 220 else 320, if (go) GoEase else ChromeSpring) {
            if (go) {
                if (forward) store.goForward() else store.goBack()
            }
        }
    }

    private fun settle(target: Float, millis: Int, easing: Easing, done: () -> Unit) {
        job?.cancel()
        job = scope.launch {
            animate(x, target, animationSpec = tween(millis, easing = easing)) { value, _ -> x = value }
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
                store = store,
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

/**
 * The tab on the other side, as the design shows its page: a new tab page where a tab is new or empty, else its small
 * picture, else its name.
 */
@Composable
private fun NeighborPage(
    store: BrowserStore,
    tab: MobileTab?,
    bitmap: Bitmap?,
    offset: () -> Float,
    showNew: Boolean,
) {
    val context = LocalContext.current
    val prefs = remember { ChromePrefs.of(context) }
    Box(
        Modifier
            .fillMaxSize()
            .graphicsLayer { translationX = offset() }
            .background(sid.bg),
        contentAlignment = Alignment.Center,
    ) {
        when {
            showNew -> StartPage(store, store.state.privateMode, prefs, {}, {}, Modifier.fillMaxSize())
            tab != null && tab.isStartPage && !tab.loading -> {
                StartPage(store, tab.`private`, prefs, {}, {}, Modifier.fillMaxSize())
            }
            bitmap != null -> Image(
                bitmap = bitmap.asImageBitmap(),
                contentDescription = null,
                modifier = Modifier.fillMaxSize(),
                contentScale = ContentScale.Crop,
                alignment = Alignment.TopCenter,
            )
            tab != null -> ChromeText(
                text = tabLabel(tab),
                size = 18f,
                modifier = Modifier.padding(horizontal = 32.dp),
                weight = 620,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
                align = TextAlign.Center,
            )
        }
    }
}

/**
 * What shows from under the page while it slides for back or forward: the ground, dimmed more the less of it is
 * uncovered, the soft shadow the page casts on it, and an arrow that grows with the pull.
 */
@Composable
private fun EdgeBackdrop(state: SwipeState) {
    Box(
        Modifier
            .fillMaxSize()
            .background(sid.bg)
            .drawBehind {
                drawRect(Color.Black, alpha = 0.32f * (1f - (abs(state.x) / state.width).coerceIn(0f, 1f)))
                val reach = 34.dp.toPx()
                val toward = if (state.edgeForward) 1f else -1f
                val edge = if (state.edgeForward) size.width + state.x else state.x
                drawRect(
                    brush = Brush.horizontalGradient(
                        0f to Color.Black.copy(alpha = 0.14f),
                        0.5f to Color.Black.copy(alpha = 0.044f),
                        1f to Color.Transparent,
                        startX = edge,
                        endX = edge + toward * reach,
                    ),
                    topLeft = Offset(if (state.edgeForward) edge else edge - reach, 0f),
                    size = Size(reach, size.height),
                )
            },
    ) {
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
                .background(sid.accent, CircleShape),
            contentAlignment = Alignment.Center,
        ) {
            SidIcon(if (state.edgeForward) "fwd" else "back", size = 22.dp, tint = sid.onAccent, stroke = 2.2f)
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
