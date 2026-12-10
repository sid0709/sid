package org.sid.browser.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import kotlin.math.abs
import kotlin.math.max
import org.sid.browser.R
import uniffi.sid_mobile.MobileSecurity

/** The pill while a swipe moves between tabs: how far the finger has gone, and the name of the tab coming in. */
internal class PillSlide(val x: Float, val ghost: String, val ghostIsNew: Boolean)

/**
 * The icon of the pill's left button, as the design picks it (`pillText`): a magnifier on the new tab page, a warning
 * for a page that is not secure, a shield when the blocker is on for the page, else a lock.
 */
internal fun pillIcon(security: MobileSecurity, shielded: Boolean): String = when {
    security == MobileSecurity.NONE -> "search"
    security == MobileSecurity.NOT_SECURE -> "warn"
    shielded -> "shield"
    else -> "lock"
}

/**
 * The closed address pill (`.addr`): the security button at one end, reload or stop at the other and the host between
 * them, centred. A tap opens it for typing. With [gestures] the middle also takes the swipes of a phone (sideways for
 * tabs, up for the tab grid, a long press for the menu); [slide] shows a swipe in progress; [progress] draws the line
 * along the bottom that shows how far the page has loaded.
 */
@Composable
internal fun AddressBar(
    host: String,
    security: MobileSecurity,
    shielded: Boolean,
    loading: Boolean,
    onStartEditing: () -> Unit,
    onReloadOrStop: () -> Unit,
    modifier: Modifier = Modifier,
    progress: Int? = null,
    gestures: Modifier? = null,
    slide: PillSlide? = null,
) {
    var width by remember { mutableFloatStateOf(1f) }
    val editLabel = stringResource(R.string.address_edit)
    val middle = gestures?.semantics {
        role = Role.Button
        onClick(label = editLabel) {
            onStartEditing()
            true
        }
    } ?: Modifier.chromeClickable(onClickLabel = editLabel, onClick = onStartEditing)
    val insecure = security == MobileSecurity.NOT_SECURE
    Box(modifier.height(48.dp).clip(CircleShape).background(sid.pillSolid)) {
        Row(Modifier.fillMaxSize(), verticalAlignment = Alignment.CenterVertically) {
            SecurityButton(security, shielded, onStartEditing)
            Box(
                Modifier
                    .weight(1f)
                    .fillMaxHeight()
                    .clipToBounds()
                    .onSizeChanged { size -> width = max(1f, size.width.toFloat()) }
                    .then(middle)
                    .padding(horizontal = 2.dp),
                contentAlignment = Alignment.Center,
            ) {
                val reached = if (slide == null) 0f else (abs(slide.x) / (width * 0.55f)).coerceIn(0f, 1f)
                Row(
                    Modifier.graphicsLayer {
                        translationX = slide?.x ?: 0f
                        alpha = 1f - reached * 0.9f
                    },
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    if (insecure) NotSecureTag()
                    ChromeText(
                        text = host.ifEmpty { stringResource(R.string.address_hint) },
                        size = 15.5f,
                        weight = if (host.isEmpty()) 450 else 620,
                        color = when {
                            insecure -> sid.warn
                            host.isEmpty() -> sid.muted
                            else -> sid.ink
                        },
                        spacing = -0.012f,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                if (slide != null && slide.ghost.isNotEmpty()) {
                    ChromeText(
                        text = slide.ghost,
                        size = 15.5f,
                        weight = 620,
                        color = if (slide.ghostIsNew) sid.accent else sid.ink,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.graphicsLayer {
                            translationX = slide.x + (if (slide.x < 0f) width else -width) * 0.78f
                            alpha = reached
                        },
                    )
                }
            }
            if (host.isNotEmpty() || loading) ReloadButton(loading, onReloadOrStop)
        }
        ProgressLine(progress, Modifier.align(Alignment.BottomStart))
    }
}

/** The button at the pill's left end (`.addr-sec`): what is known about the page's connection, and a tap to type. */
@Composable
private fun SecurityButton(security: MobileSecurity, shielded: Boolean, onClick: () -> Unit) {
    val icon = pillIcon(security, shielded)
    val tint = when (icon) {
        "warn" -> sid.warn
        "shield" -> sid.accent
        else -> sid.muted
    }
    val description = if (security == MobileSecurity.SECURE) stringResource(R.string.address_secure) else null
    Box(
        Modifier
            .size(width = 46.dp, height = 48.dp)
            .chromeClickable(onClick = onClick)
            .semantics { if (description != null) contentDescription = description },
        contentAlignment = Alignment.Center,
    ) { SidIcon(icon, size = 20.dp, tint = tint) }
}

/** The button at the pill's right end (`.addr-act`): reload, or stop while the page loads. */
@Composable
private fun ReloadButton(loading: Boolean, onClick: () -> Unit) {
    val description = stringResource(if (loading) R.string.browser_stop else R.string.browser_reload)
    Box(
        Modifier
            .size(width = 46.dp, height = 48.dp)
            .chromeClickable(onClick = onClick)
            .semantics { contentDescription = description },
        contentAlignment = Alignment.Center,
    ) { SidIcon(if (loading) "x" else "reload", size = 20.dp, tint = sid.muted) }
}

/** The small "not secure" label in front of a page's host (`.tag`). */
@Composable
private fun NotSecureTag() {
    ChromeText(
        text = stringResource(R.string.address_not_secure),
        size = 11f,
        modifier = Modifier
            .clip(RoundedCornerShape(6.dp))
            .background(sid.warn.copy(alpha = 0.16f))
            .padding(horizontal = 6.dp, vertical = 2.dp),
        weight = 700,
        color = sid.warn,
        maxLines = 1,
    )
}
