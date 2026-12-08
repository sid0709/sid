package org.sid.browser.agent

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.EaseInOut
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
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
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import java.time.LocalDate
import java.time.format.DateTimeFormatter
import java.util.Locale

/*
 * The lock screen preview: what a notification from Sid looks like, and the one thing it will not let you do —
 * approve something that can't be undone without unlocking first.
 */

@Composable
internal fun LockScreen(st: AgentState, top: Dp, bottom: Dp, onOpen: () -> Unit) {
    var auth by remember { mutableStateOf(false) }
    var gone by remember { mutableStateOf(setOf<Int>()) }
    LaunchedEffect(auth) {
        if (auth) {
            delay(900)
            auth = false
            onOpen()
        }
    }
    val blink = rememberInfiniteTransition(label = "lk")
    val pulse by blink.animateFloat(1f, .4f, infiniteRepeatable(tween(750, easing = EaseInOut), RepeatMode.Reverse), label = "pulse")
    val attention = AgData.CLUB_TITLE

    Box(
        Modifier.fillMaxSize().pointerInput(Unit) { },
    ) {
        // the wallpaper
        Canvas(Modifier.fillMaxSize()) {
            drawRect(Brush.verticalGradient(0f to Color(0xFF0B1330), .5f to Color(0xFF141B3D), 1f to Color(0xFF0A1026)))
            val r1 = 520.dp.toPx()
            drawRect(Brush.radialGradient(0f to Color(0xFF3C63E0), .62f to Color.Transparent, center = Offset(size.width * .3f, size.height * .08f), radius = r1))
            val r2 = 480.dp.toPx()
            drawRect(Brush.radialGradient(0f to Color(0xFF2A9DB8), .6f to Color.Transparent, center = Offset(size.width * .92f, size.height * .72f), radius = r2))
        }
        Column(Modifier.fillMaxSize(), horizontalAlignment = Alignment.CenterHorizontally) {
            // the island
            Row(
                Modifier.padding(top = top + 10.dp).height(40.dp).defaultMinSize(minWidth = 130.dp).widthIn(max = 340.dp)
                    .shadow(12.dp, RoundedCornerShape(20.dp), clip = false, ambientColor = Color.Black.copy(alpha = .4f), spotColor = Color.Black.copy(alpha = .4f))
                    .clip(RoundedCornerShape(20.dp)).background(Color.Black).padding(start = 6.dp, end = 14.dp),
                horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically,
            ) {
                AgOrb(28.dp, state = OrbState.Needs)
                Column {
                    AgText(attention, size = 12.5f, weight = 700, color = Color.White, lh = 1.15f, maxLines = 1, ellipsis = true)
                    AgText("Needs a check before submitting", size = 10.5f, color = Color(0xFFFFC766), lh = 1.15f, maxLines = 1)
                }
                Box(Modifier.size(8.dp).alpha(pulse).shadow(8.dp, CircleShape, clip = false, ambientColor = Ag.Amber, spotColor = Ag.Amber).background(Ag.Amber, CircleShape))
            }
            // the clock
            Column(Modifier.padding(top = 22.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                AgText(LocalDate.now().format(DateTimeFormatter.ofPattern("EEEE, MMM d", Locale.ENGLISH)), size = 15f, weight = 600, color = Color.White.copy(alpha = .85f), lh = 1.3f)
                AgText("15:12", size = 84f, weight = 300, color = Color.White, ls = -.04f, lh = 1.05f, tnum = true)
            }
            // the widget
            Row(
                Modifier.padding(top = 14.dp).clip(RoundedCornerShape(22.dp)).background(rgba(255, 255, 255, .14f)).padding(start = 12.dp, end = 18.dp, top = 10.dp, bottom = 10.dp),
                horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically,
            ) {
                AgOrb(30.dp, state = st.orb)
                Column {
                    AgText("Today · 3 things to hand over", size = 14f, weight = 700, color = Color.White, lh = 1.3f)
                    AgText("1 running · 1 to confirm · 2 scheduled", size = 12f, color = Color.White.copy(alpha = .8f), lh = 1.3f)
                }
            }
            Box(Modifier.weight(1f))
            // the notifications
            Column(Modifier.fillMaxWidth().padding(start = 10.dp, end = 10.dp, bottom = 10.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Note(1, gone, amber = true, title = "Needs your OK", text = "$attention · please check before submitting", time = "now") {
                    Row(Modifier.padding(top = 10.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        NoteBtn("Open to check", true, Modifier.weight(1f)) { auth = true }
                        NoteBtn("Later", false, Modifier.weight(1f)) { gone = gone + 1 }
                    }
                    Row(Modifier.padding(top = 8.dp), horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                        AgIcon("lock", size = 13.dp, tint = Color.White.copy(alpha = .75f))
                        AgText("Approvals that can't be undone need you to unlock first", size = 11.5f, color = Color.White.copy(alpha = .75f), lh = 1.3f)
                    }
                }
                Note(2, gone, amber = false, title = "Done", text = "Dawn News · summarized the private-mode article in 3 lines", time = "3 min ago") {}
                Note(3, gone, amber = false, title = "Your turn to choose", text = "Compared 3 dinner options", time = "12 min ago") {}
            }
            Row(Modifier.fillMaxWidth().padding(start = 38.dp, end = 38.dp, top = 4.dp, bottom = 8.dp), horizontalArrangement = Arrangement.SpaceBetween) {
                listOf("sun", "globe").forEach {
                    Box(Modifier.size(48.dp).clip(CircleShape).background(rgba(255, 255, 255, .14f)), contentAlignment = Alignment.Center) { AgIcon(it, size = 22.dp, tint = Color.White) }
                }
            }
            Box(
                Modifier.padding(bottom = bottom + 12.dp).size(140.dp, 29.dp).tap(scale = 1f) { st.lock = false },
                contentAlignment = Alignment.Center,
            ) { Box(Modifier.fillMaxWidth().height(5.dp).clip(RoundedCornerShape(3.dp)).background(Color.White.copy(alpha = .85f))) }
        }
        if (auth) {
            Column(Modifier.fillMaxSize().background(rgba(5, 8, 20, .7f)), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(10.dp, Alignment.CenterVertically)) {
                Box(Modifier.size(56.dp).alpha(pulse).border(2.5.dp, Color.White, RoundedCornerShape(17.dp)))
                AgText("Face ID", size = 14f, weight = 700, color = Color.White, lh = 1.3f, align = TextAlign.Center)
            }
        }
    }
}

@Composable
private fun Note(id: Int, gone: Set<Int>, amber: Boolean, title: String, text: String, time: String, actions: @Composable () -> Unit) {
    val shape = RoundedCornerShape(22.dp)
    AnimatedVisibility(visible = id !in gone, exit = fadeOut(tween(300)) + slideOutHorizontally(tween(350)) { -30 }) {
        Column(
            Modifier.fillMaxWidth().clip(shape).background(rgba(40, 48, 80, .78f), shape)
                .border(if (amber) 1.5.dp else 1.dp, if (amber) rgba(255, 176, 32, .6f) else rgba(255, 255, 255, .12f), shape)
                .padding(horizontal = 14.dp, vertical = 12.dp),
        ) {
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.Top) {
                AgOrb(30.dp, state = if (amber) OrbState.Needs else OrbState.Idle)
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(1.dp)) {
                    AgText(title, size = 14.5f, weight = 700, color = Color.White, lh = 1.3f)
                    AgText(text, size = 13f, color = Color.White.copy(alpha = .82f), lh = 1.35f)
                }
                AgText(time, size = 11.5f, color = Color.White.copy(alpha = .7f), lh = 1.3f, maxLines = 1)
            }
            actions()
        }
    }
}

@Composable
private fun NoteBtn(label: String, primary: Boolean, modifier: Modifier, onClick: () -> Unit) {
    Box(
        modifier.height(40.dp).clip(RoundedCornerShape(20.dp)).background(if (primary) Color(0xFF5584FB) else rgba(255, 255, 255, .16f)).tap(onClick = onClick),
        contentAlignment = Alignment.Center,
    ) { AgText(label, size = 14f, weight = 700, color = Color.White, lh = 1.2f) }
}
