package org.sid.browser.ui.library

import android.view.ViewGroup
import androidx.activity.compose.BackHandler
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.compose.ui.window.DialogWindowProvider
import androidx.core.view.WindowCompat
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import org.sid.browser.R
import org.sid.browser.ui.sid

/** What a sheet holds: [label] names it for screen readers, [content] fills it under the grab handle. */
internal class LibrarySheet(val label: String, val content: @Composable ColumnScope.(close: () -> Unit) -> Unit)

/** How long the sheet takes to rise or sink (the design's `.sheet` transition). */
private const val SHEET_MS = 420

/** How long the scrim takes to fade. */
private const val SCRIM_MS = 300

/** The sheet waits this many heights below the bottom of the screen (the design's `translateY(104%)`). */
private const val WAITING_AT = 1.04f

/** The sheet is never taller than this share of the page. */
private const val MAX_SHARE = 0.88f

/** A drag past this share of the height lets go of the sheet. */
private const val DISMISS_SHARE = 0.28f

/** A quicker flick than this, in dp per second, lets go of the sheet. */
private const val DISMISS_SPEED = 600

private val TOP_ROUNDED = RoundedCornerShape(topStart = 28.dp, topEnd = 28.dp)

/** The shadow the design casts above the sheet (`0 -12px 44px rgba(0,0,0,.22)`), as near as Android's shadow gets. */
private val SHADOW = Color.Black.copy(alpha = 0.22f)

/**
 * The sheet of [overlays] (the design's `.sheet`): a scrim over the page and the sheet rising from the bottom. Tapping
 * the scrim, the back button and dragging the handle down all slide it away.
 */
@Composable
internal fun BoxScope.SheetHost(overlays: LibraryOverlays) {
    val request = overlays.sheet
    val shown = rememberHeld(request)
    val open = request != null
    val scrim = remember { Animatable(0f) }
    val rise = remember { Animatable(0f) }
    var height by remember { mutableFloatStateOf(0f) }
    var drag by remember { mutableFloatStateOf(0f) }
    BackHandler(enabled = open) { overlays.closeSheet() }
    val present = rememberPresent(open) { opening ->
        coroutineScope {
            launch { scrim.animateTo(if (opening) 1f else 0f, tween(SCRIM_MS, easing = CSS_EASE)) }
            launch { rise.animateTo(if (opening) 1f else 0f, tween(SHEET_MS, easing = EASE)) }
        }
    }
    if (!present || shown == null) return

    val density = LocalDensity.current
    val flick = with(density) { DISMISS_SPEED.dp.toPx() }
    val barBottom = WindowInsets.navigationBars.union(WindowInsets(bottom = 8.dp))
    BoxWithConstraints(Modifier.matchParentSize()) {
        val limit = maxHeight * MAX_SHARE
        Box(
            Modifier
                .matchParentSize()
                .graphicsLayer { alpha = scrim.value * (1f - (drag / maxOf(height, 1f)).coerceIn(0f, 1f)) }
                .background(sid.scrim)
                .clickable(
                    interactionSource = remember { MutableInteractionSource() },
                    indication = null,
                    onClickLabel = stringResource(R.string.common_close),
                ) { overlays.closeSheet() },
        )
        Column(
            Modifier
                .align(Alignment.BottomCenter)
                .fillMaxWidth()
                .imePadding()
                .graphicsLayer {
                    alpha = if (height == 0f) 0f else 1f
                    translationY = (1f - rise.value) * height * WAITING_AT + drag
                }
                .shadow(24.dp, TOP_ROUNDED, clip = false, ambientColor = SHADOW, spotColor = SHADOW)
                .clip(TOP_ROUNDED)
                .background(sid.sheet)
                .heightIn(max = limit)
                .onSizeChanged { height = it.height.toFloat() }
                // A tap on the sheet itself is the sheet's: it must not fall through to the scrim.
                .pointerInput(Unit) { detectTapGestures { } }
                .semantics { paneTitle = shown.label },
        ) {
            Box(
                Modifier
                    .fillMaxWidth()
                    .height(28.dp)
                    .draggable(
                        state = rememberDraggableState { delta -> drag = (drag + delta).coerceAtLeast(0f) },
                        orientation = Orientation.Vertical,
                        onDragStopped = { velocity ->
                            if (drag > height * DISMISS_SHARE || velocity > flick) {
                                // Hand the distance dragged to the rise and the scrim, so both carry on from where the finger left them.
                                scrim.snapTo(scrim.value * (1f - (drag / maxOf(height, 1f)).coerceIn(0f, 1f)))
                                rise.snapTo((1f - drag / maxOf(height * WAITING_AT, 1f)).coerceIn(0f, 1f))
                                drag = 0f
                                overlays.closeSheet()
                            } else {
                                animate(drag, 0f, animationSpec = tween(SHEET_MS, easing = EASE)) { value, _ -> drag = value }
                            }
                        },
                    ),
                contentAlignment = Alignment.Center,
            ) {
                Box(
                    Modifier
                        .width(40.dp)
                        .height(5.dp)
                        .clip(RoundedCornerShape(3.dp))
                        .background(sid.muted.copy(alpha = 0.5f)),
                )
            }
            Column(
                Modifier
                    .weight(1f, fill = false)
                    .verticalScroll(rememberScrollState())
                    .padding(horizontal = 16.dp)
                    .windowInsetsPadding(barBottom)
                    .padding(bottom = 20.dp),
            ) {
                shown.content(this) { overlays.closeSheet() }
            }
        }
    }
}

/**
 * The same sheet in a window of its own, for a screen that is not a library page: the add-bookmark sheet asks for a
 * folder's name this way. [onDismiss] is called once the sheet has slid away.
 */
@Composable
internal fun SheetWindow(sheet: LibrarySheet, onDismiss: () -> Unit) {
    val overlays = remember { LibraryOverlays().also { it.open(sheet) } }
    LaunchedEffect(overlays.sheet) {
        if (overlays.sheet == null) {
            delay(SHEET_MS.toLong())
            onDismiss()
        }
    }
    Dialog(
        onDismissRequest = { overlays.closeSheet() },
        properties = DialogProperties(
            dismissOnClickOutside = false,
            usePlatformDefaultWidth = false,
            decorFitsSystemWindows = false,
        ),
    ) {
        val view = LocalView.current
        val dark = sid.dark
        // The scrim and the rise are the sheet's own: the window must neither dim, pop in nor leave a margin.
        SideEffect {
            val window = (view.parent as? DialogWindowProvider)?.window ?: return@SideEffect
            window.setDimAmount(0f)
            window.setWindowAnimations(android.R.style.Animation)
            window.setLayout(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT)
            WindowCompat.getInsetsController(window, view).apply {
                isAppearanceLightStatusBars = !dark
                isAppearanceLightNavigationBars = !dark
            }
        }
        Box(Modifier.fillMaxSize()) { SheetHost(overlays) }
    }
}
