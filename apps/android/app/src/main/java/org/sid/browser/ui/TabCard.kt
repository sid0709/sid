@file:OptIn(ExperimentalFoundationApi::class)

package org.sid.browser.ui

import android.graphics.Bitmap
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.LocalTextStyle
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.util.VelocityTracker
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.util.lerp
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import org.sid.browser.R
import uniffi.sid_mobile.MobileTab
import uniffi.sid_mobile.displayHost
import kotlin.math.abs
import kotlin.math.min
import kotlin.math.roundToInt

/** What a tab is called on its card, and the host its tile is made from (empty for the start page). */
internal data class TabLabel(val title: String, val host: String)

/**
 * The name of [tab]: its page's title, else its host, else its address; the start page and a tab with nothing to show
 * have names of their own ([newTabTitle], [untitled]).
 */
internal fun tabLabel(tab: MobileTab, newTabTitle: String, untitled: String): TabLabel {
    val host = if (tab.isStartPage) "" else displayHost(tab.address)
    val title = when {
        tab.isStartPage -> newTabTitle
        tab.title.isNotEmpty() -> tab.title
        host.isNotEmpty() -> host
        tab.address.isNotEmpty() -> tab.address
        else -> untitled
    }
    return TabLabel(title, host)
}

/**
 * A card dragged sideways: how far it is (in dp), and with that how much it tilts and fades (the design's `bindCard`).
 * Let go past 96 dp, or fast, it flies off and the tab closes; otherwise it springs back.
 */
private class CardSwipe {
    var x by mutableFloatStateOf(0f)
        private set
    var tilt by mutableFloatStateOf(0f)
        private set
    var alpha by mutableFloatStateOf(1f)
        private set
    var job: Job? = null

    /** Puts the card [dx] dp from where it rests: it tilts a degree for every 36 dp and fades out over 240 dp. */
    fun follow(dx: Float) {
        x = dx
        tilt = dx / 36f
        alpha = 1f - min(.85f, abs(dx) / 240f)
    }

    /** Lets go at [velocity] dp a second: back to rest, or away (and then [onGone]). */
    suspend fun settle(velocity: Float, onGone: () -> Unit) {
        val x0 = x
        val tilt0 = tilt
        val alpha0 = alpha
        if (abs(x0) <= 96f && abs(velocity) <= 550f) {
            animate(0f, 1f, animationSpec = tween(300, easing = SwitcherSpring)) { p, _ ->
                x = x0 * (1f - p)
                tilt = tilt0 * (1f - p)
                alpha = alpha0 + (1f - alpha0) * p
            }
            return
        }
        val side = if (x0 > 0f) 1f else -1f
        animate(0f, 1f, animationSpec = tween(220, easing = SwitcherEaseIn)) { p, _ ->
            x = x0 + (side * 340f - x0) * p
            tilt = tilt0 + (side * 14f - tilt0) * p
            alpha = alpha0 * (1f - p)
        }
        onGone()
    }
}

/**
 * One card of the tab switcher (`.card`): the page's tile and name with a close button, then its picture. A tap selects
 * the tab, a long press asks for the menu (the card's header is then the [onLongPress] anchor), a swipe sideways closes
 * it. The active card has a ring in the brand colour and is marked selected for screen readers.
 */
@Composable
internal fun TabSwitcherCard(
    tab: MobileTab,
    label: TabLabel,
    active: Boolean,
    preview: Bitmap?,
    pageWidth: Dp,
    onSelect: () -> Unit,
    onClose: () -> Unit,
    onLongPress: (Rect) -> Unit,
    modifier: Modifier = Modifier,
) {
    val density = LocalDensity.current.density
    val scope = rememberCoroutineScope()
    val swipe = remember { CardSwipe() }
    val closeTab by rememberUpdatedState(onClose)
    val head = remember { SwitcherAnchor() }
    val look = animateFloatAsState(if (active) 1f else 0f, tween(200), label = "card look")
    val line = sid.line
    val brand = sid.brand
    Box(
        modifier = modifier
            .pointerInput(Unit) {
                val tracker = VelocityTracker()
                var total = 0f
                detectHorizontalDragGestures(
                    onDragStart = {
                        swipe.job?.cancel()
                        tracker.resetTracking()
                        total = 0f
                    },
                    onHorizontalDrag = { change, amount ->
                        change.consume()
                        total += amount
                        // The card moves with the finger, so the speed comes from how far the finger went in all.
                        tracker.addPosition(change.uptimeMillis, Offset(total, 0f))
                        swipe.follow(swipe.x + amount / density)
                    },
                    onDragEnd = {
                        val speed = tracker.calculateVelocity().x / density
                        swipe.job = scope.launch { swipe.settle(speed) { closeTab() } }
                    },
                    onDragCancel = { swipe.follow(0f) },
                )
            }
            .graphicsLayer {
                translationX = swipe.x * density
                rotationZ = swipe.tilt
                alpha = swipe.alpha
                // A fading card is not drawn into a buffer of its own size, which would cut off its ring and shadow.
                compositingStrategy = CompositingStrategy.ModulateAlpha
            }
            .drawBehind {
                // Resting: `0 0 0 1px line, 0 4px 14px rgba(10,20,40,.07)`.
                // Selected: `0 0 0 2.5px brand, 0 8px 20px rgba(10,20,40,.14)`.
                val t = look.value
                val shade = Color(10, 20, 40, (lerp(.07f, .14f, t) * 255f).roundToInt())
                drawBoxShadow(shade, blur = lerp(14f, 20f, t).dp, dy = lerp(4f, 8f, t).dp, radius = 20.dp)
                drawBoxRing(lerp(line, brand, t), width = lerp(1f, 2.5f, t).dp, radius = 20.dp)
            },
    ) {
        Column(
            modifier = Modifier
                .clip(RoundedCornerShape(20.dp))
                .background(sid.card)
                .semantics { selected = active }
                .combinedClickable(
                    interactionSource = remember { MutableInteractionSource() },
                    indication = null,
                    onLongClickLabel = stringResource(R.string.common_more_options),
                    onLongClick = { onLongPress(head.bounds) },
                    onClick = onSelect,
                ),
        ) {
            CardHead(label = label, anchor = head, onClose = onClose)
            TabThumb(tab = tab, label = label, preview = preview, pageWidth = pageWidth)
        }
    }
}

/** The title row of a card (`.card-h`, 40 high): the site's small tile, its name, and the close button. */
@Composable
private fun CardHead(label: TabLabel, anchor: SwitcherAnchor, onClose: () -> Unit) {
    Row(
        modifier = Modifier.fillMaxWidth().height(40.dp).switcherAnchor(anchor).padding(start = 10.dp, end = 3.dp),
        horizontalArrangement = Arrangement.spacedBy(7.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        SmallFav(label.host)
        SwitcherText(label.title, switcherStyle(sid.ink, 12.5f, 650), Modifier.weight(1f), maxLines = 1)
        SwitcherPress(
            onClick = onClose,
            modifier = Modifier.size(36.dp),
            description = stringResource(R.string.tabs_close_tab, label.title),
        ) { SidIcon("x", size = 16.dp, tint = sid.muted) }
    }
}

/** The 18 dp tile of a site (`.fav.sm`). */
@Composable
private fun SmallFav(host: String) {
    // The tile sets its letter with Material's Text, whose 24 sp line is taller than this tile and would push the letter down.
    val plain = LocalTextStyle.current.copy(lineHeight = TextUnit.Unspecified, letterSpacing = TextUnit.Unspecified)
    CompositionLocalProvider(LocalTextStyle provides plain) {
        SiteFav(host = host, label = host, size = 18.dp, radius = 6.dp, fontSize = 10.sp)
    }
}
