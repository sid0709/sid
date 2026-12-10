package org.sid.browser.ui

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp

/**
 * What stays of the bars while they are away (`.mini`): a small pill with the site that brings them back. It comes in
 * from the side of the bar it stands for, a little smaller, and leaves the same way.
 */
@Composable
internal fun BoxScope.MiniPill(visible: Boolean, label: String, icon: String, onTop: Boolean, onClick: () -> Unit) {
    val shape = RoundedCornerShape(17.dp)
    val shift = with(LocalDensity.current) { 16.dp.roundToPx() } * (if (onTop) -1 else 1)
    val widest = (LocalConfiguration.current.screenWidthDp * 0.72f).dp
    AnimatedVisibility(
        visible = visible,
        modifier = Modifier
            .align(if (onTop) Alignment.TopCenter else Alignment.BottomCenter)
            .then(if (onTop) Modifier else Modifier.aboveSystemBar())
            .padding(8.dp),
        enter = fadeIn(tween(250)) +
            slideInVertically(tween(340, easing = ChromeEase)) { shift } +
            scaleIn(tween(340, easing = ChromeEase), initialScale = 0.9f),
        exit = fadeOut(tween(250)) +
            slideOutVertically(tween(340, easing = ChromeEase)) { shift } +
            scaleOut(tween(340, easing = ChromeEase), targetScale = 0.9f),
    ) {
        Row(
            Modifier
                .height(34.dp)
                .widthIn(max = widest)
                .chromeShadow(shape)
                .clip(shape)
                .background(sid.chromeSolid)
                .chromeClickable(onClick = onClick)
                .padding(start = 11.dp, end = 14.dp),
            horizontalArrangement = Arrangement.spacedBy(7.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            SidIcon(icon, size = 15.dp, tint = sid.muted)
            ChromeText(label, 13.5f, weight = 620, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
    }
}
