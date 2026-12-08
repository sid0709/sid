package org.sid.browser.ui

import android.graphics.Bitmap
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import org.sid.browser.R
import org.sid.browser.agent.SidMark
import uniffi.sid_mobile.MobileTab
import kotlin.math.roundToInt

/** The picture area of a card is this much taller than it is wide (`--th` is the card's width times 1.3). */
private const val THUMB_HEIGHT = 1.3f

/**
 * The picture area of a card (`.thumb`): a hairline on top, then the page, the new tab page, or for a private tab a
 * mask instead of a page (the design never shows a private page). A page that has no picture yet shows its tile.
 * [pageWidth] is the width of the screen the page is drawn for, which the new tab page needs to shrink right.
 */
@Composable
internal fun TabThumb(tab: MobileTab, label: TabLabel, preview: Bitmap?, pageWidth: Dp, modifier: Modifier = Modifier) {
    val line = sid.line
    Box(
        modifier = modifier
            .fillMaxWidth()
            .aspectRatio(1f / THUMB_HEIGHT)
            .background(sid.bg)
            .drawBehind { drawRect(line, size = Size(size.width, 1.dp.toPx())) }
            .clearAndSetSemantics { },
    ) {
        Box(Modifier.fillMaxSize().padding(top = 1.dp), contentAlignment = Alignment.Center) {
            when {
                tab.`private` -> PrivateThumb()
                tab.isStartPage -> NewTabThumb(pageWidth)
                preview != null -> {
                    val image = remember(preview) { preview.asImageBitmap() }
                    Image(
                        bitmap = image,
                        contentDescription = null,
                        contentScale = ContentScale.Crop,
                        alignment = Alignment.TopCenter,
                        modifier = Modifier.fillMaxSize(),
                    )
                }
                else -> SiteFav(host = label.host, label = label.host, size = 54.dp, radius = 18.dp, fontSize = 22.sp)
            }
        }
    }
}

/** What a private card shows instead of its page (`.thumb-priv`): a mask and its name on the wash colour. */
@Composable
private fun PrivateThumb() {
    Column(
        modifier = Modifier.fillMaxSize().background(sid.wash),
        verticalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterVertically),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        SidIcon("mask", size = 34.dp, tint = sid.accent)
        SwitcherText(stringResource(R.string.switcher_private_tab), switcherStyle(sid.accent, 12f, 650), maxLines = 1)
    }
}

/**
 * The new tab page, drawn the way the design draws the page of a card: the page at the size of a screen, shrunk to the
 * card. It keeps the page's layout (the name, the search box, two rows of site tiles, two cards) and leaves the sites out.
 */
@Composable
private fun NewTabThumb(pageWidth: Dp) {
    // The name is a picture of the page, so it keeps its size when the person makes the system's text larger.
    val wordmark = with(LocalDensity.current) { 32.dp.toSp() }
    val hint = with(LocalDensity.current) { 16.5.dp.toSp() }
    ScaledPage(pageWidth) {
        Column(
            modifier = Modifier.fillMaxSize().background(sid.bg).padding(start = 18.dp, end = 18.dp, top = 30.dp),
            verticalArrangement = Arrangement.spacedBy(26.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth().padding(top = 6.dp),
                horizontalArrangement = Arrangement.spacedBy(10.dp, Alignment.CenterHorizontally),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                SidMark(width = 30.dp, tint = sid.brand)
                BasicText(
                    text = stringResource(R.string.app_name),
                    style = TextStyle(
                        color = sid.ink,
                        fontSize = wordmark,
                        fontWeight = FontWeight(790),
                        letterSpacing = (-.035).em,
                    ),
                )
            }
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(54.dp)
                    .clip(RoundedCornerShape(27.dp))
                    .background(sid.wash)
                    .border(1.dp, sid.line, RoundedCornerShape(27.dp))
                    .padding(horizontal = 20.dp),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                SidIcon("search", size = 21.dp, tint = sid.muted)
                BasicText(
                    text = stringResource(R.string.newtab_search_hint),
                    style = TextStyle(color = sid.muted, fontSize = hint),
                    maxLines = 1,
                )
            }
            Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
                repeat(2) {
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        repeat(4) {
                            Box(Modifier.weight(1f).height(83.dp), contentAlignment = Alignment.TopCenter) {
                                Box(Modifier.size(58.dp).clip(RoundedCornerShape(19.dp)).background(sid.pill))
                            }
                        }
                    }
                }
            }
            repeat(2) {
                Box(Modifier.fillMaxWidth().height(94.dp).clip(RoundedCornerShape(22.dp)).background(sid.wash))
            }
        }
    }
}

/**
 * Lays [content] out as a page [pageWidth] wide and as tall as the box needs at that scale, then shrinks it to the box's
 * width from the top left (the design's `.thumb-in`: `scale(var(--k))` from `0 0`).
 */
@Composable
private fun ScaledPage(pageWidth: Dp, content: @Composable () -> Unit) {
    Layout(content = content, modifier = Modifier.fillMaxSize().clipToBounds()) { measurables, constraints ->
        val boxWidth = constraints.maxWidth
        val boxHeight = constraints.maxHeight
        val page = pageWidth.roundToPx().coerceAtLeast(1)
        val shrink = boxWidth.toFloat() / page
        val placeable = measurables.first().measure(Constraints.fixed(page, (boxHeight / shrink).roundToInt()))
        layout(boxWidth, boxHeight) {
            placeable.placeWithLayer(0, 0) {
                scaleX = shrink
                scaleY = shrink
                transformOrigin = TransformOrigin(0f, 0f)
            }
        }
    }
}
