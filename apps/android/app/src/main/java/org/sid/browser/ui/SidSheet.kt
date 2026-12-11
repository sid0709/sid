package org.sid.browser.ui

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.CubicBezierEasing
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
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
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
import kotlinx.coroutines.launch
import org.sid.browser.R

/** The design's `--ease`: the curve every sheet slides on. */
internal val SheetEase = CubicBezierEasing(.2f, .8f, .2f, 1f)

/** The design's `--spring`: a small overshoot, for the tiles and the switch. */
internal val SheetSpring = CubicBezierEasing(.34f, 1.4f, .5f, 1f)

/** Slide in and out take .42 s, the scrim .3 s (`.sheet` and `.scrim` in `overlays.css`). */
private const val SLIDE_MS = 420
private const val FADE_MS = 300

/** Where a hidden sheet waits: a little more than its own height below the screen (`translateY(104%)`). */
private const val HIDDEN = 1.04f

/** A drag past this share of the sheet's height, or a flick faster than [FLICK_DP] a second, closes it. */
private const val DISMISS_SHARE = .28f
private const val FLICK_DP = 600

private val SheetShape = RoundedCornerShape(topStart = 28.dp, topEnd = 28.dp)

/**
 * What a sheet is told to do. [dismiss] slides it away and then runs [then], or, with none, the `onDismiss` the sheet was
 * given. The sheet takes no more input from the first call on, so a double tap does its action once.
 */
@Stable
internal class SheetState {
    var leaving by mutableStateOf(false)
        private set
    internal var after: (() -> Unit)? = null
        private set

    fun dismiss(then: (() -> Unit)? = null) {
        if (leaving) return
        after = then
        leaving = true
    }
}

@Composable
internal fun rememberSheetState(): SheetState = remember { SheetState() }

/** The modifier that lets a header drag its sheet down (the design's `.sh-h`); [SheetHeader] applies it. */
internal val LocalSheetDrag = staticCompositionLocalOf<Modifier> { Modifier }

/**
 * The design's bottom sheet (`.sheet`): a rounded panel on the `sheet` colour that rises over a scrim, with a grab handle.
 * It is as tall as its content up to 88 % of the screen, then scrolls. A tap on the scrim, the back button, or a drag of
 * the handle or the header closes it; a drag of more than 28 % of its height, or a quick flick, carries it away.
 * [label] is what a screen reader announces. The content sits in a column 16 dp from the sides.
 */
@Composable
internal fun SidSheet(
    onDismiss: () -> Unit,
    label: String,
    state: SheetState = rememberSheetState(),
    content: @Composable ColumnScope.() -> Unit,
) {
    val leave by rememberUpdatedState(onDismiss)
    val dark = sid.dark
    val flickPx = with(LocalDensity.current) { FLICK_DP.dp.toPx() }
    var height by remember { mutableIntStateOf(0) }
    var drag by remember { mutableFloatStateOf(0f) }
    val slide = remember { Animatable(HIDDEN) }
    val fade = remember { Animatable(0f) }

    LaunchedEffect(Unit) {
        launch { fade.animateTo(1f, tween(FADE_MS)) }
        slide.animateTo(0f, tween(SLIDE_MS, easing = SheetEase))
    }
    LaunchedEffect(state.leaving) {
        if (!state.leaving) return@LaunchedEffect
        // A drag may have left the sheet part of the way down: carry on from there.
        if (height > 0) slide.snapTo(slide.value + drag / height)
        drag = 0f
        launch { fade.animateTo(0f, tween(FADE_MS)) }
        slide.animateTo(HIDDEN, tween(SLIDE_MS, easing = SheetEase))
        (state.after ?: leave)()
    }

    val dragModifier = Modifier.draggable(
        state = rememberDraggableState { delta -> drag = (drag + delta).coerceAtLeast(0f) },
        orientation = Orientation.Vertical,
        onDragStopped = { velocity ->
            if (height > 0 && (drag > height * DISMISS_SHARE || velocity > flickPx)) {
                state.dismiss()
            } else {
                animate(drag, 0f, animationSpec = tween(SLIDE_MS, easing = SheetEase)) { value, _ -> drag = value }
            }
        },
    )

    Dialog(
        onDismissRequest = { state.dismiss() },
        properties = DialogProperties(
            dismissOnClickOutside = false,
            usePlatformDefaultWidth = false,
            decorFitsSystemWindows = false,
        ),
    ) {
        val view = LocalView.current
        // The dialog window draws nothing of its own: no dim (the scrim is ours), no pop-in, bars that suit the scrim.
        SideEffect {
            val window = (view.parent as? DialogWindowProvider)?.window ?: return@SideEffect
            window.setDimAmount(0f)
            window.setWindowAnimations(android.R.style.Animation)
            WindowCompat.getInsetsController(window, view).apply {
                isAppearanceLightStatusBars = !dark
                isAppearanceLightNavigationBars = !dark
            }
        }
        BoxWithConstraints(Modifier.fillMaxSize()) {
            val tallest = maxHeight * .88f
            Box(
                Modifier
                    .fillMaxSize()
                    .graphicsLayer { alpha = fade.value * (1f - (drag / height.coerceAtLeast(1)).coerceIn(0f, 1f)) }
                    .background(sid.scrim)
                    .clickable(
                        interactionSource = remember { MutableInteractionSource() },
                        indication = null,
                        onClickLabel = stringResource(R.string.common_close),
                    ) { state.dismiss() },
            )
            Column(
                Modifier
                    .align(Alignment.BottomCenter)
                    .imePadding()
                    .fillMaxWidth()
                    .heightIn(max = tallest)
                    .onSizeChanged { height = it.height }
                    .graphicsLayer { translationY = slide.value * size.height + drag }
                    .shadow(20.dp, SheetShape, clip = false, ambientColor = Color.Black.copy(alpha = .22f), spotColor = Color.Black.copy(alpha = .22f))
                    .clip(SheetShape)
                    .background(sid.sheet)
                    // A tap on the sheet is not a tap on the scrim behind it.
                    .pointerInput(Unit) { detectTapGestures { } }
                    .semantics { paneTitle = label },
            ) {
                Box(Modifier.fillMaxWidth().height(28.dp).then(dragModifier), contentAlignment = Alignment.Center) {
                    Box(Modifier.size(width = 40.dp, height = 5.dp).clip(RoundedCornerShape(3.dp)).background(sid.muted.copy(alpha = .5f)))
                }
                Column(
                    Modifier
                        .weight(1f, fill = false)
                        .verticalScroll(rememberScrollState())
                        // `--sb`: the system bar below, but at least 8 dp, and 20 dp more under the last row.
                        .windowInsetsPadding(WindowInsets.navigationBars.union(WindowInsets(bottom = 8.dp)))
                        .padding(start = 16.dp, end = 16.dp, bottom = 20.dp),
                ) {
                    CompositionLocalProvider(LocalSheetDrag provides dragModifier) { content() }
                }
            }
            if (state.leaving) {
                // Leaving takes a moment: until it is done nothing under the finger may act.
                Box(
                    Modifier.fillMaxSize().pointerInput(Unit) {
                        awaitPointerEventScope {
                            while (true) awaitPointerEvent().changes.forEach { it.consume() }
                        }
                    },
                )
            }
        }
    }
}
