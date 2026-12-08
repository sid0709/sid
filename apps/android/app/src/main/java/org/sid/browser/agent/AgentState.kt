package org.sid.browser.agent

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect

/** The sheets of the home. */
internal sealed interface SheetKind {
    /** When and where to run: the pass at [threadIndex], or (with [mission]) where a running mission carries on. */
    data class Where(val threadIndex: Int, val mission: Mission? = null) : SheetKind
    data class Node(val id: String) : SheetKind
    data object Memory : SheetKind
    data class MemEdit(val id: String) : SheetKind
    data class Detail(val m: Mission) : SheetKind
    data object Help : SheetKind
    data object Intro : SheetKind
    data object Modes : SheetKind
    data class Confirm(val label: String, val onOk: () -> Unit) : SheetKind
}

internal fun initialPane(scene: Scene): Int = when (scene) {
    Scene.Today -> 0
    Scene.MsApprove, Scene.MsChoose, Scene.MsPerson, Scene.MsError, Scene.MsRevoked, Scene.MsRun, Scene.MsDone, Scene.MsSched, Scene.Detail -> 2
    else -> 1
}

internal fun missionsFor(scene: Scene): List<Mission> = when (scene) {
    Scene.MsApprove, Scene.Lock -> listOf(AgData.approve())
    Scene.MsChoose -> listOf(AgData.choose())
    Scene.MsPerson -> listOf(AgData.blocked(ErrKind.Login))
    Scene.MsError -> listOf(AgData.blocked(ErrKind.Site))
    Scene.MsRevoked -> listOf(AgData.blocked(ErrKind.Perm))
    Scene.MsRun -> AgData.running()
    Scene.MsDone, Scene.Detail -> AgData.finished()
    else -> emptyList()
}

/**
 * Everything the home shows and lets you touch. It only holds what the screens need to react to taps and drags;
 * nothing here reaches the browser core or the agent harness. The little "behaviours" that make the demo feel alive
 * are extension functions in AgentActions.kt.
 */
internal class AgentState(val scene: Scene) {
    val nodes = mutableStateListOf<AgNode>().apply { addAll(AgData.nodes) }
    val mems = mutableStateListOf<Mem>().apply { addAll(AgData.mems) }
    val cut = mutableStateListOf<String>()
    val thread = mutableStateListOf<Th>().apply { addAll(threadFor(scene)) }
    val today = mutableStateListOf<TodayItem>().apply { addAll(AgData.today) }
    val sched = mutableStateListOf<Sched>().apply { addAll(AgData.sched) }
    val missions = mutableStateListOf<Mission>().apply { addAll(missionsFor(scene)) }
    val hist = mutableStateListOf<Hist>().apply { addAll(AgData.hist) }

    var pane by mutableIntStateOf(initialPane(scene))
    var sheet by mutableStateOf<SheetKind?>(null)
    var leashPop by mutableStateOf(false)
    var xray by mutableStateOf(false)
    var lock by mutableStateOf(false)
    var amnesia by mutableStateOf(false)
    var leash by mutableIntStateOf(1)
    var eye by mutableIntStateOf(0)
    var flashId by mutableStateOf<String?>(null)

    /** Which part of the missions pane to scroll to once ("sched" or "fin"). */
    var msScroll by mutableStateOf<String?>(when (scene) { Scene.MsDone -> "fin"; Scene.MsSched -> "sched"; else -> null })

    // the dinner questions: what was answered so far
    var people by mutableIntStateOf(0)
    var minutes by mutableIntStateOf(0)

    // a to-do dragged towards Sid's orb (positions are in the home's own coordinates)
    var dragTitle by mutableStateOf<String?>(null)
    var dragAt by mutableStateOf(Offset.Zero)
    var orbRect by mutableStateOf(Rect.Zero)
    var homeAt by mutableStateOf(Offset.Zero)
    var hitPad by mutableFloatStateOf(26f)
    val catching: Boolean get() = dragTitle != null && orbRect.inflate(hitPad).contains(dragAt)

    var toastMsg by mutableStateOf("")
    var toastSub by mutableStateOf("")
    var toastLabel by mutableStateOf<String?>(null)
    var toastFn by mutableStateOf<(() -> Unit)?>(null)
    var toastGen by mutableIntStateOf(0)

    fun toast(msg: String, sub: String = "", label: String? = null, fn: (() -> Unit)? = null) {
        toastMsg = msg
        toastSub = sub
        toastLabel = label
        toastFn = fn
        toastGen++
    }

    val attention: List<Mission> get() = missions.filter { it.state == MState.Needs || it.state == MState.Blocked || it.state == MState.Error }
    val running: List<Mission> get() = missions.filter { it.state == MState.Running || it.state == MState.Paused || it.state == MState.Queued }
    val finished: List<Mission> get() = missions.filter { it.state == MState.Done || it.state == MState.Stopped }
    val hot: Set<String> get() = missions.filter { it.state == MState.Running || it.state == MState.Needs || it.state == MState.Paused }.flatMap { it.use }.toSet()
    val orb: OrbState get() = when {
        attention.isNotEmpty() -> OrbState.Needs
        missions.any { it.state == MState.Running } -> OrbState.Run
        else -> OrbState.Idle
    }
    val todayBadge: Int get() = today.count { !it.done && it.mission != null && !it.bySid && !it.running }
    val webOn: Boolean get() = nodes.first { it.id == "web" }.on
    val focus: Boolean get() = thread.lastOrNull().let { it is Th.Pass || it is Th.Ask }

    fun node(id: String): AgNode = nodes.first { it.id == id }

    fun setNode(id: String, on: Boolean, perm: Int? = null) {
        val i = nodes.indexOfFirst { it.id == id }
        if (i >= 0) nodes[i] = nodes[i].copy(on = on, perm = perm ?: nodes[i].perm)
    }

    /** The overlays a scene opens straight away. */
    fun openScene() {
        when (scene) {
            Scene.Where -> sheet = SheetKind.Where(thread.indexOfLast { it is Th.Pass })
            Scene.XRay -> xray = true
            Scene.Node -> sheet = SheetKind.Node("mail")
            Scene.Leash -> leashPop = true
            Scene.Mem -> sheet = SheetKind.Memory
            Scene.MemEdit -> sheet = SheetKind.MemEdit("quick")
            Scene.Detail -> sheet = SheetKind.Detail(AgData.detail())
            Scene.Lock -> lock = true
            Scene.Intro -> sheet = SheetKind.Intro
            Scene.Help -> sheet = SheetKind.Help
            Scene.Modes -> sheet = SheetKind.Modes
            Scene.MsRevoked -> setNode("mail", false)
            else -> Unit
        }
    }
}
