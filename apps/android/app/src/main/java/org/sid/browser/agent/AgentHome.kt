package org.sid.browser.agent

import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.EaseInOut
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import kotlin.math.roundToInt

/*
 * The agent home: three places (Today · Sid · Missions) under one sky, a dock that morphs, sheets, a map of what Sid
 * is connected to, and a lock screen preview. On a wide screen the three places sit side by side.
 */

@Composable
internal fun AgentHome(st: AgentState, onExit: () -> Unit, modifier: Modifier = Modifier, backText: String = "New tab") {
    val statusTop = WindowInsets.statusBars.asPaddingValues().calculateTopPadding()
    val navBottom = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
    val imeBottom = WindowInsets.ime.asPaddingValues().calculateBottomPadding()
    val lift = maxOf(navBottom, imeBottom)
    val density = LocalDensity.current.density
    SideEffect { st.hitPad = 26f * density }
    LaunchedEffect(Unit) { st.openScene() }

    BackHandler {
        when {
            st.lock -> st.lock = false
            st.sheet != null -> st.sheet = null
            st.leashPop -> st.leashPop = false
            st.xray -> st.xray = false
            st.pane != 1 -> st.goPane(1)
            else -> onExit()
        }
    }

    BoxWithConstraints(modifier.fillMaxSize().background(Ag.Bg).onGloballyPositioned { st.homeAt = it.positionInRoot() }) {
        val screenW = maxWidth
        val wide = screenW >= 760.dp
        val short = maxHeight < 760.dp
        val dockSpace = 76.dp + navBottom
        val pager = rememberPagerState(initialPage = st.pane) { 3 }
        LaunchedEffect(st.pane) { if (!wide && pager.currentPage != st.pane) pager.animateScrollToPage(st.pane) }
        LaunchedEffect(pager) { snapshotFlow { pager.settledPage }.collect { if (!wide) st.pane = it } }

        AgSky(if (wide) 0f else -(pager.currentPage + pager.currentPageOffsetFraction) * 22f)

        Column(Modifier.fillMaxSize()) {
            TopBar(st, backText, onExit, statusTop, screenW * .44f)
            if (wide) {
                Row(Modifier.fillMaxWidth().weight(1f)) {
                    Box(Modifier.weight(1f).fillMaxSize()) { TodayPane(st, short, dockSpace) }
                    Box(
                        Modifier.weight(1.35f).fillMaxSize()
                            .background(Brush.verticalGradient(listOf(rgba(255, 255, 255, .02f), Color.Transparent)))
                            .drawBehind {
                                drawLine(Ag.Line, Offset(0f, 0f), Offset(0f, size.height), 1.dp.toPx())
                                drawLine(Ag.Line, Offset(size.width, 0f), Offset(size.width, size.height), 1.dp.toPx())
                            },
                    ) { StagePane(st, wide = true, short = short, dockSpace = dockSpace) }
                    Box(Modifier.weight(1f).fillMaxSize()) { MissionsPane(st, short, true, dockSpace) }
                }
            } else {
                HorizontalPager(state = pager, modifier = Modifier.fillMaxWidth().weight(1f), beyondViewportPageCount = 2) { page ->
                    when (page) {
                        0 -> TodayPane(st, short, dockSpace)
                        1 -> StagePane(st, wide = false, short = short, dockSpace = dockSpace)
                        else -> MissionsPane(st, short, false, dockSpace)
                    }
                }
            }
        }

        AgentDock(
            st, wide,
            Modifier.align(Alignment.BottomStart)
                .padding(start = if (wide) screenW / 3.35f + 14.dp else 10.dp, bottom = lift + 6.dp)
                .then(if (wide) Modifier.width(screenW * 1.35f / 3.35f - 28.dp) else Modifier.padding(end = 10.dp)),
        )

        AnimatedVisibility(st.xray, enter = fadeIn(tween(400)) + scaleIn(tween(400, easing = AgEase), initialScale = 1.03f), exit = fadeOut(tween(200))) {
            XrayOverlay(st, statusTop, navBottom)
        }

        val scrimOn = st.sheet != null || st.leashPop
        val scrimA by animateFloatAsState(if (scrimOn) 1f else 0f, tween(300), label = "scrim")
        if (scrimA > 0.01f) {
            Box(
                Modifier.fillMaxSize().background(rgba(2, 6, 16, .6f).copy(alpha = .6f * scrimA))
                    .pointerInput(scrimOn) { if (scrimOn) detectTapGestures { st.sheet = null; st.leashPop = false } },
            )
        }
        SheetHost(st, wide, navBottom, Modifier.align(Alignment.BottomCenter))

        AnimatedVisibility(
            st.leashPop, Modifier.align(Alignment.TopEnd).padding(end = 12.dp, top = statusTop + 58.dp),
            enter = fadeIn(tween(180)) + scaleIn(tween(320, easing = AgSpring), initialScale = .92f, transformOrigin = TransformOrigin(.92f, 0f)),
            exit = fadeOut(tween(160)) + scaleOut(tween(200), targetScale = .96f, transformOrigin = TransformOrigin(.92f, 0f)),
        ) { LeashPop(st, Modifier.widthIn(max = 336.dp).fillMaxWidth()) }

        FlyChip(st)
        ToastHost(st, lift + 6.dp + 68.dp + 10.dp, Modifier.align(Alignment.BottomCenter))

        AnimatedVisibility(st.lock, enter = fadeIn(tween(450)) + scaleIn(tween(450, easing = AgEase), initialScale = 1.04f), exit = fadeOut(tween(250))) {
            LockScreen(st, statusTop, navBottom, onOpen = { st.lock = false; st.focusMission(st.attention.firstOrNull()?.id ?: "") })
        }
    }
}

// ---------------------------------------------------------------- the top bar

@Composable
private fun TopBar(st: AgentState, backText: String, onBack: () -> Unit, top: Dp, backMax: Dp) {
    Row(
        Modifier.fillMaxWidth().padding(start = 12.dp, end = 12.dp, top = top + 10.dp, bottom = 6.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically,
    ) {
        Row(
            Modifier.height(40.dp).widthIn(max = backMax).clip(RoundedCornerShape(20.dp)).background(Ag.Pill).tap(onClick = onBack).padding(start = 8.dp, end = 14.dp),
            horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically,
        ) {
            AgIcon("back", size = 18.dp, tint = Ag.Ink)
            Box(Modifier.size(18.dp).clip(RoundedCornerShape(6.dp)).background(Ag.Wash), contentAlignment = Alignment.Center) { SidMark(width = 10.dp, tint = Ag.Brand) }
            AgText(backText, size = 13.5f, weight = 650, lh = 1.2f, maxLines = 1, ellipsis = true)
        }
        ModeLabel(st, Modifier.weight(1f))
        Row(
            Modifier.height(40.dp).clip(RoundedCornerShape(20.dp)).background(Ag.Pill).tap { st.leashPop = !st.leashPop }.padding(start = 10.dp, end = 14.dp),
            horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically,
        ) {
            AgIcon("shield", size = 17.dp, tint = Ag.Accent)
            AgText(LEASH[st.leash].first, size = 13.5f, weight = 720, color = Ag.Accent, lh = 1.2f, maxLines = 1)
        }
    }
}

@Composable
private fun ModeLabel(st: AgentState, modifier: Modifier) {
    val t = rememberInfiniteTransition(label = "eye")
    val p by t.animateFloat(1f, .45f, infiniteRepeatable(tween(1200, easing = EaseInOut), RepeatMode.Reverse), label = "eyeP")
    Row(
        modifier.height(40.dp).tap(scale = 1f) { st.sheet = SheetKind.Modes },
        horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally), verticalAlignment = Alignment.CenterVertically,
    ) {
        Canvas(Modifier.size(9.dp)) {
            val c = center
            if (st.amnesia) {
                drawCircle(rgba(147, 162, 194, .2f), 7.5.dp.toPx(), c)
                drawCircle(Ag.Muted, 4.5.dp.toPx(), c)
            } else {
                drawCircle(Brush.radialGradient(0f to rgba(83, 210, 240, .9f * p), 1f to Color.Transparent, center = c, radius = 14.dp.toPx()), 14.dp.toPx(), c)
                drawCircle(rgba(83, 210, 240, .2f), 7.5.dp.toPx(), c)
                drawCircle(Ag.Glow, 4.5.dp.toPx(), c)
            }
        }
        AgText(if (st.amnesia) "Agent · not remembering" else "Agent", size = 14f, weight = 740, ls = .01f, lh = 1.2f, maxLines = 1)
    }
}

// ---------------------------------------------------------------- how much to hand over

@Composable
private fun LeashPop(st: AgentState, modifier: Modifier) {
    val shape = RoundedCornerShape(24.dp)
    Column(
        modifier.shadow(24.dp, shape, clip = false, ambientColor = Color.Black.copy(alpha = .6f), spotColor = Color.Black.copy(alpha = .6f))
            .clip(shape).background(Ag.Sheet, shape).border(1.dp, Ag.Line, shape).padding(14.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        AgText("How much should Sid do on its own?", size = 16f, weight = 700, ls = -.01f, lh = 1.3f)
        Seg3(LEASH.map { it.first }, st.leash, { st.leash = it }, icons = LEASH.map { it.second })
        AgText(LEASH[st.leash].third, size = 13f, color = Ag.SoftText, lh = 1.5f, modifier = Modifier.defaultMinSize(minHeight = 20.dp))
        Row(
            Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp)).background(rgba(255, 139, 123, .08f)).border(1.dp, rgba(255, 139, 123, .2f), RoundedCornerShape(14.dp)).padding(horizontal = 12.dp, vertical = 10.dp),
            horizontalArrangement = Arrangement.spacedBy(9.dp),
        ) {
            AgIcon("lock", size = 16.dp, tint = Color(0xFFFFA99C), modifier = Modifier.padding(top = 2.dp))
            Lead(
                "Things that can't be undone", " like submitting, paying or deleting are always asked first, whichever you pick. Payments and passwords are never used.",
                size = 12.5f, color = Ag.Muted, lh = 1.5f,
            )
        }
        Row(
            Modifier.fillMaxWidth().clip(RoundedCornerShape(18.dp)).background(Ag.Wash).padding(horizontal = 14.dp, vertical = 12.dp),
            horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(Modifier.weight(1f)) {
                AgText("Don't remember this time", size = 14.5f, weight = 700, lh = 1.4f)
                AgText("I won't use or save memories", size = 12.5f, color = Ag.Muted, lh = 1.4f)
            }
            AgSwitch(st.amnesia, { st.amnesia = it })
        }
        AgText(
            "See the gesture guide", size = 13f, weight = 700, color = Ag.Accent, lh = 1.2f, align = TextAlign.Center,
            modifier = Modifier.align(Alignment.CenterHorizontally).tap(scale = .96f) { st.leashPop = false; st.sheet = SheetKind.Help }.padding(vertical = 4.dp, horizontal = 2.dp),
        )
    }
}

// ---------------------------------------------------------------- the flying to-do, the toast

@Composable
private fun FlyChip(st: AgentState) {
    val title = st.dragTitle ?: return
    val shape = RoundedCornerShape(24.dp)
    Row(
        Modifier
            .offset { IntOffset((st.dragAt.x - st.homeAt.x - 40.dp.toPx()).roundToInt(), (st.dragAt.y - st.homeAt.y - 26.dp.toPx()).roundToInt()) }
            .graphicsLayer { scaleX = 1.04f; scaleY = 1.04f }
            .shadow(18.dp, shape, clip = false, ambientColor = rgba(20, 40, 140, .6f), spotColor = rgba(20, 40, 140, .6f))
            .height(48.dp).widthIn(max = 240.dp).clip(shape)
            .background(Brush.linearGradient(listOf(Color(0xFF3B63DB), Color(0xFF5584FB))), shape)
            .border(1.5.dp, Color.White.copy(alpha = .35f), shape)
            .padding(start = 10.dp, end = 16.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically,
    ) {
        AgIcon("grip", size = 18.dp, tint = Color.White.copy(alpha = .8f))
        AgText(title, size = 14f, color = Color.White, lh = 1.2f, maxLines = 1, ellipsis = true)
    }
}

@Composable
private fun ToastHost(st: AgentState, bottom: Dp, modifier: Modifier) {
    var visible by remember { mutableStateOf(false) }
    LaunchedEffect(st.toastGen) {
        if (st.toastGen == 0) return@LaunchedEffect
        visible = true
        delay(if (st.toastLabel != null) 5200L else 3200L)
        visible = false
    }
    AnimatedVisibility(
        visible, modifier.padding(bottom = bottom, start = 14.dp, end = 14.dp),
        enter = fadeIn(tween(220)) + slideInVertically(tween(320, easing = AgEase)) { 14 },
        exit = fadeOut(tween(200)) + slideOutVertically(tween(200)) { 14 },
    ) {
        val shape = RoundedCornerShape(16.dp)
        Row(
            Modifier.shadow(16.dp, shape, clip = false, ambientColor = Color.Black.copy(alpha = .3f), spotColor = Color.Black.copy(alpha = .3f))
                .clip(shape).background(Color(0xFFE9EDF5), shape).padding(start = 16.dp, end = 14.dp, top = 12.dp, bottom = 12.dp),
            horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(Modifier.weight(1f, fill = false)) {
                AgText(st.toastMsg, size = 14f, color = Color(0xFF101521), lh = 1.35f)
                if (st.toastSub.isNotEmpty()) AgText(st.toastSub, size = 12.5f, color = Color(0xFF101521).copy(alpha = .75f), lh = 1.35f)
            }
            val label = st.toastLabel
            if (label != null) {
                AgText(
                    label, size = 14f, weight = 750, color = Color(0xFF2750D6), lh = 1.2f, maxLines = 1,
                    modifier = Modifier.tap(scale = .95f) { st.toastFn?.invoke(); visible = false }.padding(horizontal = 4.dp, vertical = 6.dp),
                )
            }
        }
    }
}
