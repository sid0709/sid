package org.sid.browser.ui

import androidx.annotation.StringRes
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import kotlin.math.abs
import kotlin.math.roundToInt
import org.sid.browser.R
import uniffi.sid_mobile.MobileSite
import uniffi.sid_mobile.displayHost

/** The width of a reading-list card, and the gap between two (`.ntp-rl a`, `.ntp-rl`). */
private const val READING_CARD_DP = 210
private const val READING_GAP_DP = 12

/**
 * A card of the new tab page (`.ntp-card`): an accent icon, a bold line and a muted one, and with [onClose] a round
 * X in the corner that puts the card away.
 */
@Composable
internal fun NtpCard(
    icon: String,
    title: String,
    body: String,
    modifier: Modifier = Modifier,
    onClose: (() -> Unit)? = null,
) {
    Row(
        modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(22.dp))
            .background(sid.wash)
            .padding(horizontal = 18.dp, vertical = 16.dp),
        horizontalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        SidIcon(icon, Modifier.padding(top = 1.dp), size = 26.dp, tint = sid.accent)
        Column(Modifier.weight(1f)) {
            ChromeText(title, 15.5f, weight = 700, line = 1.5f)
            Spacer(Modifier.height(2.dp))
            ChromeText(body, 13.5f, color = sid.muted, line = 1.5f)
        }
        if (onClose != null) {
            val close = stringResource(R.string.common_close)
            // The X sticks out 8 dp to the right and 6 dp above the card's padding, as its negative margins do.
            Box(Modifier.width(26.dp).offset(y = (-6).dp), contentAlignment = Alignment.TopStart) {
                Box(
                    Modifier
                        .requiredSize(34.dp)
                        .clip(CircleShape)
                        .chromeClickable(onClick = onClose)
                        .semantics { contentDescription = close },
                    contentAlignment = Alignment.Center,
                ) { SidIcon("x", size = 16.dp, tint = sid.muted) }
            }
        }
    }
}

/**
 * The saved pages as a row of cards under a heading with a link to the whole list (`.ntp-h`, `.ntp-rl`). The row runs
 * to both edges of the screen and settles with a card at its start after a swipe.
 */
@Composable
internal fun ReadingList(sites: List<MobileSite>, onOpen: (MobileSite) -> Unit, onSeeAll: () -> Unit) {
    Column {
        Row(
            Modifier.fillMaxWidth().padding(start = 20.dp, end = 20.dp, bottom = 10.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            ChromeText(stringResource(R.string.newtab_reading_list), 13f, weight = 700, color = sid.muted, spacing = 0.03f)
            ChromeText(
                text = stringResource(R.string.newtab_see_all),
                size = 13f,
                modifier = Modifier.chromeClickable(onClick = onSeeAll),
                weight = 650,
                color = sid.accent,
            )
        }
        val scroll = rememberScrollState()
        val step = with(LocalDensity.current) { (READING_CARD_DP + READING_GAP_DP).dp.toPx() }
        LaunchedEffect(scroll, step) {
            snapshotFlow { scroll.isScrollInProgress }.collect { moving ->
                if (!moving) {
                    val target = ((scroll.value / step).roundToInt() * step).roundToInt().coerceAtMost(scroll.maxValue)
                    if (abs(target - scroll.value) > 1) scroll.animateScrollTo(target, tween(220, easing = ChromeEase))
                }
            }
        }
        Row(
            Modifier
                .fillMaxWidth()
                .horizontalScroll(scroll)
                .padding(horizontal = 18.dp)
                .height(IntrinsicSize.Max),
            horizontalArrangement = Arrangement.spacedBy(READING_GAP_DP.dp),
        ) {
            sites.forEach { site -> key(site.address) { ReadingCard(site) { onOpen(site) } } }
        }
    }
}

/** One saved page: a picture on top, its title and its host under it. */
@Composable
private fun ReadingCard(site: MobileSite, onClick: () -> Unit) {
    val host = remember(site.address) { displayHost(site.address) }
    Column(
        Modifier
            .width(READING_CARD_DP.dp)
            .fillMaxHeight()
            .clip(RoundedCornerShape(20.dp))
            .background(sid.wash)
            .chromeClickable(onClick = onClick),
    ) {
        SidArt(hue = siteHue(host.ifEmpty { site.address }), modifier = Modifier.fillMaxWidth().aspectRatio(16f / 9f))
        Column(Modifier.padding(start = 14.dp, top = 10.dp, end = 14.dp, bottom = 14.dp)) {
            ChromeText(site.title.ifEmpty { site.address }, 14f, weight = 620, line = 1.4f, maxLines = 2, overflow = TextOverflow.Ellipsis)
            ChromeText(host, 12f, Modifier.padding(top = 2.dp), weight = 450, color = sid.muted, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
    }
}

/** What private browsing does, in place of the tiles (`.ntp-priv`). */
@Composable
internal fun PrivateNotes(modifier: Modifier = Modifier) {
    Column(modifier.fillMaxWidth().padding(top = 46.dp), verticalArrangement = Arrangement.spacedBy(18.dp)) {
        Box(
            Modifier.size(64.dp).clip(RoundedCornerShape(22.dp)).background(sid.wash),
            contentAlignment = Alignment.Center,
        ) { SidIcon("mask", size = 34.dp, tint = sid.accent) }
        ChromeText(
            text = stringResource(R.string.newtab_private_title),
            size = 30f,
            modifier = Modifier.semantics { heading() },
            weight = 700,
            spacing = -0.03f,
            line = 1.2f,
        )
        Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
            PrivateNote("check", R.string.newtab_private_not_saved)
            PrivateNote("check", R.string.newtab_private_kept)
            PrivateNote("warn", R.string.newtab_private_visible)
        }
    }
}

@Composable
private fun PrivateNote(icon: String, @StringRes text: Int) {
    Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        Box(Modifier.width(22.dp)) { SidIcon(icon, Modifier.padding(top = 2.dp), size = 20.dp, tint = sid.accent) }
        ChromeText(stringResource(text), 14.5f, Modifier.weight(1f), color = sid.muted, line = 1.55f)
    }
}
