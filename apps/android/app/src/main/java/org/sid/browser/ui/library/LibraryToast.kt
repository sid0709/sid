package org.sid.browser.ui.library

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import org.sid.browser.ui.ChromePrefs
import org.sid.browser.ui.sid

/** How long a toast stays (the design's 3.2 s). */
private const val TOAST_MS = 3200L

/** Where the design lifts a toast above the foot of the screen when the address bar and toolbar sit at the bottom. */
private val ABOVE_BARS = 128.dp

/** The same when the address bar is at the top and only the toolbar's room is kept. */
private val ABOVE_TOOLBAR = 64.dp

private val TOAST_SHAPE = RoundedCornerShape(16.dp)

private val TOAST_SHADOW = Color.Black.copy(alpha = 0.3f)

/** The toast's own colours: the design inverts them, so a toast stands out from the page in every look. */
private class ToastColors(val background: Color, val ink: Color)

private val LIGHT_LOOK = ToastColors(Color(0xFF1D2433), Color(0xFFF2F5FB))
private val DARK_LOOK = ToastColors(Color(0xFFE9EDF5), Color(0xFF101521))
private val PRIVATE_LOOK = ToastColors(Color(0xFFE7DEFF), Color(0xFF1B1433))

/**
 * The toast of [overlays] (the design's `.toast`): a short message that fades in over the foot of the page and goes by
 * itself.
 */
@Composable
internal fun BoxScope.ToastHost(overlays: LibraryOverlays) {
    val toast = overlays.toast
    val shown = rememberHeld(toast)
    LaunchedEffect(toast) {
        if (toast != null) {
            delay(TOAST_MS)
            overlays.dismissToast(toast)
        }
    }
    val lift = with(LocalDensity.current) { 14.dp.roundToPx() }
    val wide = LocalConfiguration.current.screenWidthDp >= 600
    val barsAtBottom = !wide && !ChromePrefs.of(LocalContext.current).barOnTop
    AnimatedVisibility(
        visible = toast != null,
        modifier = Modifier
            .align(Alignment.BottomCenter)
            .padding(start = 14.dp, end = 14.dp, bottom = (if (barsAtBottom) ABOVE_BARS else ABOVE_TOOLBAR) + safeBottom()),
        enter = fadeIn(tween(220, easing = CSS_EASE)) + slideInVertically(tween(320, easing = EASE)) { lift },
        exit = fadeOut(tween(220, easing = CSS_EASE)) + slideOutVertically(tween(320, easing = EASE)) { lift },
    ) {
        shown?.let { ToastPill(it) }
    }
}

@Composable
private fun ToastPill(toast: LibraryToast) {
    val look = when {
        sid.isPrivate -> PRIVATE_LOOK
        sid.dark -> DARK_LOOK
        else -> LIGHT_LOOK
    }
    Column(
        Modifier
            .semantics { liveRegion = LiveRegionMode.Polite }
            .shadow(14.dp, TOAST_SHAPE, ambientColor = TOAST_SHADOW, spotColor = TOAST_SHADOW)
            .clip(TOAST_SHAPE)
            .background(look.background)
            .padding(start = 16.dp, top = 12.dp, end = 14.dp, bottom = 12.dp),
    ) {
        LibText(toast.text, 14f, color = look.ink, height = 1.35f, maxLines = 4)
    }
}
