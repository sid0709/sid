package org.sid.browser.ui.settings

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.max
import kotlinx.coroutines.delay
import org.sid.browser.ui.SidIcon
import org.sid.browser.ui.sid

// The frame of a Settings page, drawn as the design's `.ov-head`, `.set-body`, `.empty` and `.toast`.

/** The design's `--ease`. */
private val Ease = CubicBezierEasing(.2f, .8f, .2f, 1f)

/**
 * `.ov-head`: the title at 28 sp and the round buttons ([actions]) at its end, under the status bar. A page with a
 * [leading] button (the way back from a section) starts with it and the title follows.
 */
@Composable
internal fun SettingsHeader(
    title: String,
    modifier: Modifier = Modifier,
    leading: (@Composable () -> Unit)? = null,
    actions: @Composable RowScope.() -> Unit = {},
) {
    Row(
        modifier
            .fillMaxWidth()
            .statusBarsPadding()
            .padding(start = if (leading == null) 20.dp else 14.dp, top = 14.dp, end = 14.dp, bottom = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        leading?.invoke()
        SettingsText(
            text = title,
            modifier = Modifier.weight(1f).semantics { heading() },
            size = 28f,
            weight = 760,
            spacing = -.025f,
            maxLines = 2,
        )
        actions()
    }
}

/**
 * `.set-body`: what scrolls under the header, 16 dp from the sides (never wider than 720 dp) and with room under the
 * last row for the navigation bar.
 */
@Composable
internal fun SettingsBody(modifier: Modifier = Modifier, content: @Composable ColumnScope.() -> Unit) {
    val bottom = 30.dp + max(WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding(), 8.dp)
    Column(
        modifier.fillMaxSize().verticalScroll(rememberScrollState()),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Column(
            Modifier
                .widthIn(max = 720.dp)
                .fillMaxWidth()
                .padding(start = 16.dp, top = 6.dp, end = 16.dp, bottom = bottom),
            content = content,
        )
    }
}

/** `.empty`: a big accent icon over a bold line, in the middle of a page that has nothing to list. */
@Composable
internal fun SettingsEmpty(icon: String, title: String, modifier: Modifier = Modifier) {
    Column(
        modifier.fillMaxWidth().padding(horizontal = 30.dp, vertical = 56.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        SidIcon(icon, size = 42.dp, tint = sid.accent)
        SettingsText(title, size = 16.5f, weight = 700, lineHeight = 1.6f, align = TextAlign.Center)
    }
}

/** What a page tells the person once: a new object each time, so the same words twice still show twice. */
internal class SettingsMessage(val text: String)

/**
 * `.toast`: a rounded message over the bottom of the page for 3.2 s, dark on a light page and light on a dark one (the
 * design's `--inv` colours), fading in as it rises 14 dp.
 */
@Composable
internal fun BoxScope.SettingsToast(message: SettingsMessage?, onGone: () -> Unit) {
    var text by remember { mutableStateOf("") }
    LaunchedEffect(message) {
        if (message != null) {
            text = message.text
            delay(TOAST_MS)
            onGone()
        }
    }
    val back = when {
        sid.isPrivate -> Color(0xFFE7DEFF)
        sid.dark -> Color(0xFFE9EDF5)
        else -> Color(0xFF1D2433)
    }
    val ink = when {
        sid.isPrivate -> Color(0xFF1B1433)
        sid.dark -> Color(0xFF101521)
        else -> Color(0xFFF2F5FB)
    }
    val bottom = max(WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding(), 8.dp) + 24.dp
    val shift = with(LocalDensity.current) { 14.dp.roundToPx() }
    val shape = RoundedCornerShape(16.dp)
    AnimatedVisibility(
        visible = message != null,
        modifier = Modifier.align(Alignment.BottomCenter).padding(start = 14.dp, end = 14.dp, bottom = bottom),
        enter = fadeIn(tween(220)) + slideInVertically(tween(320, easing = Ease)) { shift },
        exit = fadeOut(tween(220)) + slideOutVertically(tween(320, easing = Ease)) { shift },
    ) {
        Box(
            Modifier
                .shadow(14.dp, shape, clip = false)
                .background(back, shape)
                .padding(start = 16.dp, top = 12.dp, end = 14.dp, bottom = 12.dp)
                .semantics { liveRegion = LiveRegionMode.Polite },
        ) {
            SettingsText(text, size = 14f, color = ink, lineHeight = 1.35f)
        }
    }
}

private const val TOAST_MS = 3200L
