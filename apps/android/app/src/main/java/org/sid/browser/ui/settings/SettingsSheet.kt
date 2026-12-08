package org.sid.browser.ui.settings

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.MutableTransitionState
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.rememberTransition
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.max
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.compose.ui.window.DialogWindowProvider
import androidx.core.view.WindowCompat
import kotlinx.coroutines.launch
import org.sid.browser.R
import org.sid.browser.ui.sid

// The design's bottom sheet (`.scrim`, `.sheet`, `confirmSheet` in overlays.css and overlays.js), used where Android
// would have shown an alert dialog. It lives in a window of its own so it covers the system bars too.

/** The design's `--ease`. */
private val Ease = CubicBezierEasing(.2f, .8f, .2f, 1f)

private val SheetShape = RoundedCornerShape(topStart = 28.dp, topEnd = 28.dp)

/**
 * A sheet rising from the bottom over a scrim while [visible], leaving the same way when it is not. It stays composed
 * until it has left, so [content] is drawn the whole time, and calls [onClosed] then. Back, a tap on the scrim and a
 * pull down on the handle ask to close it through [onDismiss]; with [dismissible] false none of them does (the person
 * has to use a button).
 */
@Composable
internal fun SettingsSheet(
    visible: Boolean,
    onDismiss: () -> Unit,
    dismissible: Boolean = true,
    onClosed: () -> Unit = {},
    content: @Composable ColumnScope.() -> Unit,
) {
    val state = remember { MutableTransitionState(false) }
    LaunchedEffect(visible) { state.targetState = visible }
    if (!state.currentState && !state.targetState) return
    Dialog(
        onDismissRequest = { if (dismissible) onDismiss() },
        properties = DialogProperties(
            dismissOnBackPress = dismissible,
            dismissOnClickOutside = false,
            usePlatformDefaultWidth = false,
            decorFitsSystemWindows = false,
        ),
    ) {
        DisposableEffect(Unit) { onDispose(onClosed) }
        val window = (LocalView.current.parent as? DialogWindowProvider)?.window
        val dark = sid.dark
        SideEffect {
            window?.let { shown ->
                shown.setDimAmount(0f)
                val bars = WindowCompat.getInsetsController(shown, shown.decorView)
                bars.isAppearanceLightStatusBars = !dark
                bars.isAppearanceLightNavigationBars = !dark
            }
        }
        SheetLayers(state, dismissible, onDismiss, content)
    }
}

@Composable
private fun SheetLayers(
    state: MutableTransitionState<Boolean>,
    dismissible: Boolean,
    onDismiss: () -> Unit,
    content: @Composable ColumnScope.() -> Unit,
) {
    var pulled by remember { mutableFloatStateOf(0f) }
    var height by remember { mutableIntStateOf(1) }
    val density = LocalDensity.current.density
    val scope = rememberCoroutineScope()
    val drag = rememberDraggableState { delta -> pulled = (pulled + delta).coerceAtLeast(0f) }
    // Let go past 28% of the sheet's height or with a quick flick and it leaves; else it springs back.
    val release: (Float) -> Unit = { velocity ->
        if (pulled > height * .28f || velocity > 600f * density) {
            onDismiss()
        } else {
            scope.launch {
                animate(pulled, 0f, animationSpec = tween(420, easing = Ease)) { value, _ -> pulled = value }
            }
        }
    }
    val bottom = max(WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding(), 8.dp) + 20.dp
    val transition = rememberTransition(state, label = "sheet")
    BoxWithConstraints(Modifier.fillMaxSize()) {
        transition.AnimatedVisibility(
            visible = { it },
            enter = fadeIn(tween(300)),
            exit = fadeOut(tween(300)),
        ) {
            Box(
                Modifier
                    .fillMaxSize()
                    .graphicsLayer { alpha = 1f - (pulled / height).coerceIn(0f, 1f) }
                    .background(sid.scrim)
                    .clickable(
                        interactionSource = remember { MutableInteractionSource() },
                        indication = null,
                        enabled = dismissible,
                        onClick = onDismiss,
                    ),
            )
        }
        transition.AnimatedVisibility(
            visible = { it },
            modifier = Modifier.align(Alignment.BottomCenter),
            enter = slideInVertically(tween(420, easing = Ease)) { it },
            exit = slideOutVertically(tween(420, easing = Ease)) { it },
        ) {
            Column(
                Modifier
                    .widthIn(max = 640.dp)
                    .fillMaxWidth()
                    .heightIn(max = maxHeight * .88f)
                    .onSizeChanged { height = it.height.coerceAtLeast(1) }
                    .graphicsLayer { translationY = pulled }
                    .shadow(16.dp, SheetShape, clip = false)
                    .clip(SheetShape)
                    .background(sid.sheet)
                    .pointerInput(Unit) { detectTapGestures { } },
            ) {
                val pull = Modifier.draggable(drag, Orientation.Vertical, onDragStopped = { release(it) })
                SheetHandle(if (dismissible) pull else Modifier)
                Column(
                    Modifier
                        .weight(1f, fill = false)
                        .verticalScroll(rememberScrollState())
                        .padding(start = 16.dp, end = 16.dp, bottom = bottom),
                    content = content,
                )
            }
        }
    }
}

/** `.sheet-grab`: the 28 dp strip with the little bar that a sheet is pulled down by. */
@Composable
private fun SheetHandle(modifier: Modifier) {
    Box(modifier.fillMaxWidth().height(28.dp), contentAlignment = Alignment.Center) {
        Box(Modifier.size(40.dp, 5.dp).background(sid.muted.copy(alpha = .5f), RoundedCornerShape(3.dp)))
    }
}

/** The words of a confirm sheet: a 20 sp title and, under it, the muted message. */
@Composable
internal fun SettingsSheetText(title: String, message: String?) {
    Column(Modifier.padding(start = 4.dp, top = 4.dp, end = 4.dp, bottom = 6.dp)) {
        SettingsText(title, Modifier.semantics { heading() }, size = 20f, weight = 700, spacing = -.02f)
        if (message != null) {
            Box(Modifier.height(6.dp))
            SettingsText(message, color = sid.muted, lineHeight = 1.55f)
        }
    }
}

/**
 * The buttons of a confirm sheet, 16 dp under its words and 10 dp apart: the main one ([confirm], red when [danger],
 * dimmed while not [confirmEnabled]) and under it the other way out ([secondary], Cancel unless said otherwise).
 */
@Composable
internal fun SettingsSheetButtons(
    confirm: String,
    onConfirm: () -> Unit,
    onSecondary: () -> Unit,
    danger: Boolean = false,
    confirmEnabled: Boolean = true,
    secondary: String = stringResource(R.string.common_cancel),
) {
    Column(Modifier.padding(top = 16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        SettingsButton(
            text = confirm,
            onClick = onConfirm,
            look = if (danger) ButtonLook.Danger else ButtonLook.Primary,
            enabled = confirmEnabled,
        )
        SettingsButton(text = secondary, onClick = onSecondary)
    }
}
