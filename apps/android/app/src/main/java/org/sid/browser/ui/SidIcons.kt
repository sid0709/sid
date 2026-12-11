package org.sid.browser.ui

import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import org.sid.browser.agent.ICONS
import org.sid.browser.agent.IconSpec
import org.sid.browser.agent.circ
import org.sid.browser.agent.rr

/**
 * The icons of the browser, drawn as the design draws them: 24 x 24 lines, 1.8 thick, round ends. The names are those of
 * the prototype's icon sheet (`i-back`, `i-bm`, `i-download`, ...). The ones the agent screens share are in
 * [ICONS]; the rest are here.
 */
private val BROWSER_ICONS: Map<String, IconSpec> = mapOf(
    "dots" to IconSpec(listOf(circ(5.5f, 12f, 1.9f), circ(12f, 12f, 1.9f), circ(18.5f, 12f, 1.9f)), fill = true),
    "shield-off" to IconSpec(listOf("M12 3.5l7 2.6v5.4c0 4.3-2.8 7.4-7 9-4.2-1.6-7-4.7-7-9V6.1z", "M5 5l14 14")),
    "share" to IconSpec(listOf("M12 15V4M8 7.5L12 3.5l4 4", "M6.5 11H6a1.5 1.5 0 0 0-1.5 1.5v6A1.5 1.5 0 0 0 6 20h12a1.5 1.5 0 0 0 1.5-1.5v-6A1.5 1.5 0 0 0 18 11h-.5")),
    "bm" to IconSpec(listOf("M7 4h10a1 1 0 0 1 1 1v15l-6-4.2L6 20V5a1 1 0 0 1 1-1z")),
    "bm-on" to IconSpec(listOf("M7 4h10a1 1 0 0 1 1 1v15l-6-4.2L6 20V5a1 1 0 0 1 1-1z"), fill = true),
    "book" to IconSpec(listOf("M4 5.5h5.5A2.5 2.5 0 0 1 12 8v11.5a2 2 0 0 0-2-2H4zM20 5.5h-5.5A2.5 2.5 0 0 0 12 8v11.5a2 2 0 0 1 2-2h6z")),
    "download" to IconSpec(listOf("M12 4v11M7.5 10.5L12 15l4.5-4.5M5 19h14")),
    "find" to IconSpec(listOf("M7 3.5h6.5L18 8v3.5", "M7 3.5a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2h3.5", circ(15.5f, 16.5f, 3f), "M17.8 18.8L20.5 21.5")),
    "text" to IconSpec(listOf("M3.5 18l4.2-11 4.2 11M5 14h5.4", "M13.5 18l3.2-8 3.2 8M14.7 15.5h4")),
    "folder" to IconSpec(listOf("M3.5 7.5a2 2 0 0 1 2-2h3.8l2 2.2h7.2a2 2 0 0 1 2 2V17a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z")),
    "fill" to IconSpec(listOf("M17 17L7.5 7.5M7.5 15.5v-8h8")),
    "home" to IconSpec(listOf("M4.5 11L12 4.5l7.5 6.5V19a1 1 0 0 1-1 1h-4v-5.5h-5V20h-4a1 1 0 0 1-1-1z")),
    "lock-open" to IconSpec(listOf(rr(5.5f, 10.5f, 13f, 9.5f, 2.5f), "M8.5 10.5V8a3.5 3.5 0 0 1 6.8-1.2")),
    "gate" to IconSpec(listOf("M12 3.8l8.2 8.2-8.2 8.2L3.8 12z", "M12 8.6v4.2M12 15.4v.2")),
    "volume" to IconSpec(listOf("M4 9.5h3.5L12 6v12l-4.5-3.5H4z", "M15.5 9a4 4 0 0 1 0 6M18 6.5a7.5 7.5 0 0 1 0 11")),
    "checklist" to IconSpec(listOf("M4.5 7l1.5 1.5L9 5.5M4.5 15.5L6 17l3-3M12 7h7.5M12 15.5h7.5")),
)

private val vectorCache = HashMap<String, ImageVector>()

/** The icon [name] as a vector, [stroke] thick (the design's 1.8, or what its CSS says for that place). */
internal fun sidVector(name: String, stroke: Float = 1.8f): ImageVector = vectorCache.getOrPut("$name/$stroke") {
    val spec = BROWSER_ICONS[name] ?: ICONS[name] ?: ICONS.getValue("x")
    val builder = ImageVector.Builder(name, 24.dp, 24.dp, 24f, 24f)
    spec.paths.forEachIndexed { index, path ->
        val nodes = PathParser().parsePathString(path).toNodes()
        if (spec.fill) {
            builder.addPath(nodes, fill = SolidColor(Color.Black))
        } else {
            builder.addPath(
                nodes,
                stroke = SolidColor(Color.Black),
                strokeLineWidth = spec.widths[index] ?: stroke,
                strokeLineCap = StrokeCap.Round,
                strokeLineJoin = StrokeJoin.Round,
            )
        }
    }
    builder.build()
}

/** A design icon. [size] is the box of the design's `.ic` (24 unless the CSS says otherwise). */
@Composable
internal fun SidIcon(
    name: String,
    modifier: Modifier = Modifier,
    size: Dp = 24.dp,
    tint: Color = sid.ink,
    stroke: Float = 1.8f,
) {
    Image(
        imageVector = sidVector(name, stroke),
        contentDescription = null,
        modifier = modifier.size(size),
        colorFilter = ColorFilter.tint(tint),
    )
}
