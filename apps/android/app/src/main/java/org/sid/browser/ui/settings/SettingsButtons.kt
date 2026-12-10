package org.sid.browser.ui.settings

import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import org.sid.browser.ui.SidIcon
import org.sid.browser.ui.sid

// The design's buttons: the round one of a header (`.ic-btn`), the wide one (`.btn`), the small one at the end of a row
// (`.chip-btn`) and the plain accent text (`.sw-txt`).

/** How a wide button looks: on the wash colour, filled with the accent colour, or on the wash with red text. */
internal enum class ButtonLook { Plain, Primary, Danger }

/** An icon turning round once in 0.8 s, the design's `.spin`: something is being done. */
@Composable
internal fun SettingsSpinner(
    modifier: Modifier = Modifier,
    size: Dp = 24.dp,
    tint: Color = sid.accent,
) {
    val turn by rememberInfiniteTransition(label = "spinner").animateFloat(
        initialValue = 0f,
        targetValue = 360f,
        animationSpec = infiniteRepeatable(tween(800, easing = LinearEasing), RepeatMode.Restart),
        label = "spinnerAngle",
    )
    SidIcon("reload", modifier.rotate(turn), size, tint)
}

/** `.ic-btn`: a 44 dp round button on the wash colour, the pill colour while pressed. */
@Composable
internal fun SettingsRoundButton(
    icon: String,
    description: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val source = remember { MutableInteractionSource() }
    val pressed by source.collectIsPressedAsState()
    Box(
        modifier
            .size(44.dp)
            .clip(CircleShape)
            .background(if (pressed) sid.pill else sid.wash)
            .clickable(interactionSource = source, indication = null, role = Role.Button, onClick = onClick)
            .semantics { contentDescription = description },
        contentAlignment = Alignment.Center,
    ) {
        SidIcon(icon, size = 24.dp)
    }
}

/**
 * `.btn`: a 50 dp tall button across the page, bold, with an optional [icon] in front (turning when [spinning]). It is
 * dimmed when not [enabled] and a little darker while pressed.
 */
@Composable
internal fun SettingsButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    look: ButtonLook = ButtonLook.Plain,
    icon: String? = null,
    spinning: Boolean = false,
    enabled: Boolean = true,
) {
    val source = remember { MutableInteractionSource() }
    val pressed by source.collectIsPressedAsState()
    val shape = RoundedCornerShape(15.dp)
    val ink = when (look) {
        ButtonLook.Plain -> sid.ink
        ButtonLook.Primary -> sid.onAccent
        ButtonLook.Danger -> sid.danger
    }
    Row(
        modifier
            .fillMaxWidth()
            .height(50.dp)
            .alpha(if (enabled) 1f else .4f)
            .clip(shape)
            .background(if (look == ButtonLook.Primary) sid.accent else sid.wash)
            .drawWithContent {
                drawContent()
                if (pressed) drawRect(Color.Black.copy(alpha = .06f))
            }
            .clickable(
                interactionSource = source,
                indication = null,
                enabled = enabled,
                role = Role.Button,
                onClick = onClick,
            ),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally),
    ) {
        if (icon != null) {
            if (spinning) SettingsSpinner(tint = ink) else SidIcon(icon, tint = ink)
        }
        SettingsText(text, size = 14f, weight = 700, color = ink, maxLines = 1)
    }
}

/** `.chip-btn`: a small 34 dp pill in the accent colour at the end of a row. */
@Composable
internal fun SettingsChip(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    description: String? = null,
    enabled: Boolean = true,
) {
    val source = remember { MutableInteractionSource() }
    val pressed by source.collectIsPressedAsState()
    Box(
        modifier
            .height(34.dp)
            .alpha(if (enabled) 1f else .4f)
            .background(if (pressed) sid.pill else sid.wash, RoundedCornerShape(17.dp))
            .clickable(
                interactionSource = source,
                indication = null,
                enabled = enabled,
                role = Role.Button,
                onClick = onClick,
            )
            .then(if (description == null) Modifier else Modifier.semantics { contentDescription = description })
            .padding(horizontal = 12.dp),
        contentAlignment = Alignment.Center,
    ) {
        SettingsText(text, size = 13f, weight = 650, color = sid.accent, maxLines = 1)
    }
}

/** `.sw-txt`: accent coloured bold text on a pill that shows the pill colour while pressed. */
@Composable
internal fun SettingsTextButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
) {
    val source = remember { MutableInteractionSource() }
    val pressed by source.collectIsPressedAsState()
    Box(
        modifier
            .heightIn(min = 46.dp)
            .widthIn(min = 64.dp)
            .alpha(if (enabled) 1f else .4f)
            .background(if (pressed) sid.pill else Color.Transparent, RoundedCornerShape(23.dp))
            .clickable(
                interactionSource = source,
                indication = null,
                enabled = enabled,
                role = Role.Button,
                onClick = onClick,
            )
            .padding(horizontal = 14.dp),
        contentAlignment = Alignment.Center,
    ) {
        SettingsText(text, size = 14f, weight = 680, color = sid.accent, maxLines = 1)
    }
}
