package org.sid.browser.agent

/*
 * The shapes of what the agent screens show. They are plain values: nothing here talks to the Rust core or to the
 * agent harness yet. The demo data that fills them lives in AgentData.kt.
 */

internal enum class NodeKind { App, Skill, Web, Mem }

/** One star of the constellation: an app, a skill, the web, or the cluster of memories. [u] and [v] are 0..1 of the map. */
internal data class AgNode(
    val id: String,
    val kind: NodeKind,
    val name: String,
    val icon: String,
    val u: Float,
    val v: Float,
    val on: Boolean,
    val perm: Int,
    val desc: String,
    val last: List<String>,
)

/** A link between two stars (a skill that uses an app). */
internal val AG_LINKS = listOf("form" to "mail", "sum" to "note", "pick" to "map", "web" to "form")

internal data class Mem(val id: String, val text: String, val detail: String, val source: String, val uses: Int, val on: Boolean = true)

internal data class TodayItem(
    val id: String,
    val time: String,
    val title: String,
    val sub: String,
    val src: String,
    val mission: String? = null,
    val bySid: Boolean = false,
    val done: Boolean = false,
    val auto: Boolean = false,
    val autoOn: Boolean = false,
    val running: Boolean = false,
)

/** A stop on the route. [flag] is 'g' for "stops and asks" and 'l' for "cannot be undone". */
internal data class Phase(val k: String, val a: Int, val b: Int, val flag: Char = ' ')

internal enum class StepS { Todo, Doing, Done }
internal enum class MState { Running, Paused, Needs, Done, Stopped, Error, Blocked, Queued }
internal enum class Dev { Phone, Mac, Cloud }
internal enum class When { Now, Later, Daily, Watch }
internal enum class ErrKind { Login, Site, Net, Perm }

/** Why an option was suggested: [tag] 0 = memory, 1 = what the person just said, 2 = the page. */
internal data class Why(val tag: Int, val text: String, val neg: Boolean = false)

internal data class Opt(
    val k: String,
    val label: String,
    val ih: Int,
    val meta: List<String>,
    val fit: String,
    val fitLevel: Int,
    val why: List<Why>,
    val primary: Boolean,
    val badge: String,
)

internal data class Confirm(
    val title: String,
    val body: String,
    val site: String,
    val rows: List<Pair<String, String>>,
    val notes: List<String>,
    val primary: String,
    val others: List<Pair<String, Boolean>>,
)

internal data class ErrInfo(val kind: ErrKind, val title: String, val why: String, val safe: String, val primary: String, val node: String? = null)

internal sealed interface Res {
    data class Rows(val title: String, val rows: List<Pair<String, String>>) : Res
    data class Items(val title: String, val items: List<String>) : Res
    data class Summary(val lines: List<String>, val source: String) : Res
}

/** A mission as the home shows it. [done] steps are finished; for Running and Needs the next one is in progress. */
internal data class Mission(
    val id: String,
    val title: String,
    val state: MState,
    val labels: List<String>,
    val done: Int,
    val phases: List<Phase>,
    val sites: List<String>,
    val use: List<String>,
    val device: Dev = Dev.Phone,
    val note: String = "",
    val stepWait: Boolean = false,
    val confirm: Confirm? = null,
    val options: List<Opt> = emptyList(),
    val optBody: String = "",
    val err: ErrInfo? = null,
    val res: Res? = null,
    val ago: String = "",
    val queueNote: String = "",
    val key: String = "",
) {
    fun step(i: Int): StepS = when {
        state == MState.Done -> StepS.Done
        i < done -> StepS.Done
        i == done && (state == MState.Running || state == MState.Needs) -> StepS.Doing
        else -> StepS.Todo
    }

    val stepCount get() = labels.size
    val current get() = labels.getOrNull(done) ?: ""
}

internal data class Sched(val id: String, val title: String, val rule: String, val watch: Boolean, val where: Dev, val on: Boolean, val next: String, val last: String)
internal data class Hist(val id: String, val title: String, val whenText: String, val res: String, val undo: String?)

/** A plan about to start: what it will touch, where it stops, how it will run. */
internal data class PassSpec(
    val key: String,
    val title: String,
    val can: String,
    val phases: List<Phase>,
    val site: String,
    val mems: List<String>,
    val gates: Int,
    val lock: Boolean,
    val eta: String,
    val params: String = "",
    val whenK: When = When.Now,
    val where: Dev = Dev.Phone,
    val leash: Int = 1,
)

/** The cards of the Sid pane. */
internal sealed interface Th {
    data class Hello(val n: Int, val chips: List<String>) : Th
    data class User(val text: String) : Th
    data class Note(val text: String, val chips: List<String> = emptyList()) : Th
    data class Ask(val q: String, val opts: List<String>, val idx: Int, val total: Int, val hint: String) : Th
    data class Pass(val spec: PassSpec) : Th
    data class Live(val m: Mission) : Th
    data class MemQ(val text: String, val src: String) : Th
    data class Answer(val text: String, val sources: List<String>, val mode: String) : Th
}

/** The review index: each screen can be opened directly (also by `adb ... --es demo <key>`). */
internal enum class Scene(val key: String, val label: String, val group: String) {
    Modes("modes", "Compare the three modes", "Modes"),
    Home("home", "Sid pane · greeting", "Agent home"),
    Pass("pass", "Mission pass", "Agent home"),
    PassLater("pass-later", "Mission pass · daily schedule", "Agent home"),
    Where("where", "Choose when and where", "Agent home"),
    XRay("xray", "Connection map", "Agent home"),
    Node("node", "Connection · permissions card", "Agent home"),
    Today("today", "Today pane", "Agent home"),
    Leash("leash", "How much to hand over", "Agent home"),
    Mem("mem", "Memory list", "Agent home"),
    MemEdit("mem-edit", "Edit a memory", "Agent home"),
    MsApprove("ms-approve", "Your turn · slide to approve", "Missions pane"),
    MsChoose("ms-choose", "Your turn · choose an option", "Missions pane"),
    MsPerson("ms-person", "Blocked · login needed", "Missions pane"),
    MsError("ms-error", "Blocked · site changed", "Missions pane"),
    MsRevoked("ms-revoked", "Blocked · permission revoked", "Missions pane"),
    MsRun("ms-run", "In progress · Mac · queued", "Missions pane"),
    MsDone("ms-done", "Finished · record", "Missions pane"),
    MsSched("ms-sched", "Scheduled and watching", "Missions pane"),
    Detail("detail", "Mission record", "Missions pane"),
    Lock("lock", "Lock screen · notifications", "Outside the app"),
    Intro("intro", "First run", "Outside the app"),
    Help("help", "Gesture guide", "Outside the app");

    companion object {
        fun of(key: String?): Scene? = entries.firstOrNull { it.key == key }
    }
}
