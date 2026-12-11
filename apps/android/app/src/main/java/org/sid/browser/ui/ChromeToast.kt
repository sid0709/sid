package org.sid.browser.ui

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay

/** How long a message stays over the page. */
private const val TOAST_MS = 3200L

/** The toast's colours (`--inv`, `--inv-ink`, `--inv-acc`): dark on a light page, light on a dark one, lilac when private. */
private class ToastColors(val ground: Color, val ink: Color, val accent: Color)

@Composable
private fun toastColors(): ToastColors = when {
    sid.isPrivate -> ToastColors(Color(0xFFE7DEFF), Color(0xFF1B1433), Color(0xFF4B2FBF))
    sid.dark -> ToastColors(Color(0xFFE9EDF5), Color(0xFF101521), Color(0xFF2750D6))
    else -> ToastColors(Color(0xFF1D2433), Color(0xFFF2F5FB), Color(0xFF9DB8FF))
}

/** The message over the page: it goes by itself after a few seconds, or when its action was taken. */
@Composable
internal fun BoxScope.ChromeToastHost(chrome: ChromeState) {
    val current = chrome.toast
    // The message stays drawn while it fades out, after the state has let go of it.
    var held by remember { mutableStateOf<ChromeToast?>(null) }
    SideEffect { if (current != null) held = current }
    LaunchedEffect(current) {
        if (current != null) {
            delay(TOAST_MS)
            chrome.dismissToast(current)
        }
    }
    val rise = with(LocalDensity.current) { 14.dp.roundToPx() }
    AnimatedVisibility(
        visible = current != null,
        modifier = Modifier.align(Alignment.BottomCenter).padding(horizontal = 14.dp, vertical = 12.dp),
        enter = fadeIn(tween(220)) + slideInVertically(tween(320, easing = ChromeEase)) { rise },
        exit = fadeOut(tween(220)) + slideOutVertically(tween(320, easing = ChromeEase)) { rise },
    ) {
        val shown = current ?: held
        if (shown != null) ToastCard(shown, chrome)
    }
}

@Composable
private fun ToastCard(toast: ChromeToast, chrome: ChromeState) {
    val colors = toastColors()
    val shape = RoundedCornerShape(16.dp)
    Row(
        Modifier
            .shadow(16.dp, shape, clip = false)
            .background(colors.ground, shape)
            .padding(start = 16.dp, top = 12.dp, end = 14.dp, bottom = 12.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        ChromeText(toast.text, 14f, Modifier.weight(1f, fill = false), color = colors.ink, line = 1.35f)
        val label = toast.actionLabel
        val action = toast.action
        if (label != null && action != null) {
            ChromeText(
                text = label,
                size = 14f,
                modifier = Modifier
                    .chromeClickable {
                        chrome.dismissToast(toast)
                        action()
                    }
                    .padding(horizontal = 4.dp, vertical = 6.dp),
                weight = 750,
                color = colors.accent,
                line = 1.35f,
                maxLines = 1,
            )
        }
    }
}
