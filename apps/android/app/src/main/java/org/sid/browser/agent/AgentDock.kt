package org.sid.browser.agent

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.EaseInOut
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.expandHorizontally
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkHorizontally
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay

/*
 * The dock: the place you are in is wide, the other two are small. In the Sid place the wide part is the composer.
 * Android has no backdrop blur in Compose, so the glass is a little more opaque than the prototype's .74.
 */

private val DockGlass = rgba(13, 21, 40, .90f)

@Composable
internal fun AgentDock(st: AgentState, wide: Boolean, modifier: Modifier = Modifier) {
    val shape = RoundedCornerShape(34.dp)
    val needs = st.attention.isNotEmpty()
    val rightCount = if (needs) st.attention.size else st.missions.count { it.state == MState.Running || it.state == MState.Paused }
    val throwing = st.dragTitle != null
    val catching = st.catching
    BoxWithConstraints(
        modifier.fillMaxWidth().height(68.dp)
            .shadow(20.dp, shape, clip = false, ambientColor = Color.Black.copy(alpha = .5f), spotColor = Color.Black.copy(alpha = .5f))
            .clip(shape).background(DockGlass, shape).border(1.dp, Ag.LineStrong, shape).padding(6.dp),
    ) {
        val total = maxWidth
        val activeW = total - 112.dp - 12.dp
        val wl by animateDpAsState(if (st.pane == 0) activeW else 56.dp, tween(460, easing = AgEase), label = "dkL")
        val wc by animateDpAsState(if (st.pane == 1) activeW else 56.dp, tween(460, easing = AgEase), label = "dkC")
        val wr by animateDpAsState(if (st.pane == 2) activeW else 56.dp, tween(460, easing = AgEase), label = "dkR")
        Row(Modifier.fillMaxSize(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            if (!wide) DockItem(wl, st.pane == 0, "sun", "Today", st.todayBadge, false, false) { st.goPane(0) }
            Center(st, if (wide) total else wc, active = wide || st.pane == 1, throwing = throwing, catching = catching)
            if (!wide) DockItem(wr, st.pane == 2, "route", "Missions", rightCount, needs, needs && st.pane != 2) { st.goPane(2) }
        }
    }
}

@Composable
private fun DockItem(w: Dp, active: Boolean, icon: String, label: String, badge: Int, amber: Boolean, ring: Boolean, onClick: () -> Unit) {
    val shape = RoundedCornerShape(28.dp)
    val bg by animateColorAsState(if (active) Ag.Wash else Color.Transparent, tween(300), label = "dkBg")
    val fg by animateColorAsState(if (active) Ag.Ink else Ag.Muted, tween(300), label = "dkFg")
    Box(
        Modifier.width(w).height(56.dp).clip(shape).background(bg, shape)
            .then(if (ring) Modifier.border(1.5.dp, rgba(255, 176, 32, .55f), shape) else Modifier)
            .tap(scale = 1f, onClick = onClick),
    ) {
        Row(Modifier.fillMaxSize(), horizontalArrangement = Arrangement.Center, verticalAlignment = Alignment.CenterVertically) {
            AgIcon(icon, size = 22.dp, tint = fg)
            AnimatedVisibility(
                visible = active,
                enter = expandHorizontally(tween(460, easing = AgEase)) + fadeIn(tween(250)),
                exit = shrinkHorizontally(tween(460, easing = AgEase)) + fadeOut(tween(200)),
            ) {
                Row {
                    Spacer(Modifier.width(8.dp))
                    AgText(label, size = 14.5f, weight = 740, color = fg, lh = 1.2f, maxLines = 1)
                }
            }
        }
        if (badge > 0) Badge(badge, amber, Modifier.align(Alignment.TopEnd).padding(top = 5.dp, end = 7.dp))
    }
}

@Composable
private fun Badge(n: Int, amber: Boolean, modifier: Modifier) {
    val t = rememberInfiniteTransition(label = "bd")
    val a by t.animateFloat(1f, .55f, infiniteRepeatable(tween(750, easing = EaseInOut), RepeatMode.Reverse), label = "bdA")
    Box(
        modifier.height(18.dp).defaultMinSize(minWidth = 18.dp).alpha(if (amber) a else 1f).clip(RoundedCornerShape(9.dp)).background(if (amber) Ag.Amber else Ag.Brand).padding(horizontal = 5.dp),
        contentAlignment = Alignment.Center,
    ) { AgText(n.toString(), size = 11f, weight = 800, color = if (amber) Color(0xFF241800) else Color.White, lh = 1f, tnum = true) }
}

@Composable
private fun Center(st: AgentState, w: Dp, active: Boolean, throwing: Boolean, catching: Boolean) {
    val shape = RoundedCornerShape(28.dp)
    val bg by animateColorAsState(
        when { throwing -> mix(Ag.Brand, Ag.Wash, .26f); active -> Ag.Wash; else -> Color.Transparent }, tween(300), label = "cBg",
    )
    val fg = if (active) Ag.Ink else Ag.Muted
    val scale by animateFloatAsState(if (catching) 1.4f else if (throwing) 1.18f else 1f, spring(dampingRatio = .6f, stiffness = 380f), label = "orbScale")
    var text by remember { mutableStateOf("") }
    var listening by remember { mutableStateOf(false) }
    LaunchedEffect(listening) { if (listening) { delay(4000); listening = false } }
    val ringMod = when {
        catching -> Modifier.shadow(18.dp, shape, clip = false, ambientColor = rgba(83, 210, 240, .8f), spotColor = rgba(83, 210, 240, .8f)).border(2.5.dp, Color(0xFF53D2F0), shape)
        throwing -> Modifier.shadow(14.dp, shape, clip = false, ambientColor = rgba(85, 132, 251, .6f), spotColor = rgba(85, 132, 251, .6f)).border(2.dp, rgba(143, 173, 255, .7f), shape)
        else -> Modifier
    }
    Row(
        Modifier.width(w).height(56.dp).then(ringMod).clip(shape).background(bg, shape),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            Modifier.size(56.dp).onGloballyPositioned { st.orbRect = it.boundsInRoot() }.tap(scale = 1f) { st.goPane(1) },
            contentAlignment = Alignment.Center,
        ) {
            AgOrb(34.dp, Modifier.graphicsLayer { scaleX = scale; scaleY = scale }, state = if (listening) OrbState.Listen else st.orb)
        }
        AnimatedVisibility(visible = active, modifier = Modifier.weight(1f), enter = fadeIn(tween(300, delayMillis = 160)), exit = fadeOut(tween(200))) {
            Row(Modifier.fillMaxHeight().padding(end = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.weight(1f).fillMaxHeight(), contentAlignment = Alignment.CenterStart) {
                    if (text.isEmpty()) AgText("Talk to Sid…", size = 15.5f, color = Ag.Muted, lh = 1.2f, maxLines = 1)
                    BasicTextField(
                        value = text, onValueChange = { text = it }, singleLine = true,
                        textStyle = agStyle(15.5f, 400, fg, 1.2f), cursorBrush = SolidColor(Ag.Accent),
                        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Send),
                        keyboardActions = KeyboardActions(onSend = { st.submit(text); text = "" }),
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
                if (text.isNotBlank()) {
                    Box(Modifier.size(42.dp).clip(CircleShape).background(Ag.Brand).tap(scale = .92f) { st.submit(text); text = "" }, contentAlignment = Alignment.Center) {
                        AgIcon("send", size = 20.dp, tint = Color.White)
                    }
                } else {
                    Box(
                        Modifier.size(42.dp).clip(CircleShape).background(if (listening) Color(0xFFE5484D) else Color.Transparent).tap(scale = .92f) { listening = !listening },
                        contentAlignment = Alignment.Center,
                    ) { AgIcon("mic", size = 20.dp, tint = if (listening) Color.White else Ag.Muted) }
                }
            }
        }
    }
}
