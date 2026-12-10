package org.sid.browser.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.foundation.text.BasicText
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.LineHeightStyle
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/** A hue from 0 to 359 that is always the same for the same text: the colour of a site's tile. */
internal fun siteHue(text: String): Int {
    var hash = 7
    for (ch in text) hash = (hash * 31 + ch.code) and 0x7fffffff
    return hash % 360
}

/** The first letter or digit of [text], upper case; "?" when there is none. */
internal fun favLetter(text: String): String =
    text.firstOrNull { it.isLetterOrDigit() }?.uppercaseChar()?.toString() ?: "?"

/**
 * A site's tile (the design's `.fav`): a rounded square in `hsl(hue 52% 40%)` with its first letter in white. With no
 * [host] it is the Sid mark on the wash colour, which is what a new tab has. The design's sizes: 34 dp with 10 dp
 * corners and 15 sp text in lists, 18 / 6 / 10 small, 58 / 19 / 23 on the new tab page.
 */
@Composable
internal fun SiteFav(
    host: String,
    label: String = host,
    modifier: Modifier = Modifier,
    size: Dp = 34.dp,
    radius: Dp = 10.dp,
    fontSize: TextUnit = 15.sp,
) {
    val shape = RoundedCornerShape(radius)
    if (host.isEmpty()) {
        Box(modifier.size(size).clip(shape).background(sid.wash), contentAlignment = Alignment.Center) {
            org.sid.browser.agent.SidMark(width = size * 0.55f, tint = sid.brand)
        }
    } else {
        Box(
            modifier.size(size).clip(shape).background(Color.hsl(siteHue(host).toFloat(), 0.52f, 0.40f)),
            contentAlignment = Alignment.Center,
        ) {
            BasicText(
                text = favLetter(label.ifEmpty { host }),
                style = TextStyle(
                    color = Color.White,
                    fontSize = fontSize,
                    fontWeight = FontWeight(750),
                    lineHeight = fontSize,
                    lineHeightStyle = LineHeightStyle(LineHeightStyle.Alignment.Center, LineHeightStyle.Trim.Both),
                ),
                maxLines = 1,
            )
        }
    }
}

/** The corners of the hills of [SidArt], as fractions of the strip they stand in (the design's `clip-path`). */
private val HILLS = listOf(0f to .60f, .16f to .30f, .30f to .52f, .48f to .14f, .66f to .48f, .82f to .26f, 1f to .54f, 1f to 1f, 0f to 1f)

/**
 * The picture the design draws for a page that has none (`.w-img`): a slanting two-colour sky, hills, a pale sun. It
 * fills its parent; the colours come from [hue].
 */
@Composable
internal fun SidArt(hue: Int, modifier: Modifier = Modifier) {
    Canvas(modifier) {
        val w = size.width
        val h = size.height
        val top = Color.hsl(hue.toFloat(), 0.72f, 0.64f)
        val bottom = Color.hsl(((hue + 46) % 360).toFloat(), 0.62f, 0.38f)
        // CSS `linear-gradient(135deg, ..)`: the line runs to the lower right and is as long as w * sin + h * cos.
        val half = (w + h) * 0.70710678f / 2f
        val centre = Offset(w / 2f, h / 2f)
        val step = half * 0.70710678f
        drawRect(Brush.linearGradient(listOf(top, bottom), start = Offset(centre.x - step, centre.y - step), end = Offset(centre.x + step, centre.y + step)))
        // Hills: a strip from -10% to 110% across, 46% tall, 2% below the bottom, darker at its foot.
        val left = -0.10f * w
        val strip = 1.20f * w
        val stripTop = 1.02f * h - 0.46f * h
        val stripHeight = 0.46f * h
        val path = Path().apply {
            HILLS.forEachIndexed { index, (fx, fy) ->
                val x = left + fx * strip
                val y = stripTop + fy * stripHeight
                if (index == 0) moveTo(x, y) else lineTo(x, y)
            }
            close()
        }
        clipPath(path) {
            drawRect(
                Brush.verticalGradient(listOf(Color.Transparent, Color.Black.copy(alpha = .34f)), startY = stripTop, endY = stripTop + stripHeight),
                topLeft = Offset(left, stripTop),
                size = androidx.compose.ui.geometry.Size(strip, stripHeight),
            )
        }
        drawCircle(Color.White.copy(alpha = .55f), radius = 0.10f * w, center = Offset(0.68f * w + 0.10f * w, 0.14f * h + 0.10f * w))
    }
}
