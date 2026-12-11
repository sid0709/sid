package org.sid.browser.agent

/*
 * The small behaviours that make the demo feel alive: tapping a chip starts a pass, sliding it hands it off, a card
 * answers, a star is cut. They only move values around AgentState; nothing here talks to the core or the harness.
 */

private val QUESTIONS = listOf(
    Triple("How many people?", listOf("1 person" to 1, "2 people" to 2, "4 people" to 4), "Using your memory “Weeknight dinners under 20 min”."),
    Triple("How long is okay?", listOf("Under 10 min" to 10, "Under 15 min" to 15, "Doesn't matter" to 99), "Your answers are only used for this mission."),
)

private val HELLO_KEYS = listOf("club", "dinner", "news")

private fun askCard(idx: Int): Th.Ask {
    val q = QUESTIONS[idx]
    return Th.Ask(q.first, q.second.map { it.first }, idx, QUESTIONS.size, q.third)
}

internal fun AgentState.goPane(i: Int) {
    pane = i.coerceIn(0, 2)
}

internal fun AgentState.update(id: String, f: (Mission) -> Mission) {
    val i = missions.indexOfFirst { it.id == id }
    if (i >= 0) missions[i] = f(missions[i])
}

internal fun AgentState.focusMission(id: String) {
    goPane(2)
    flashId = id
}

/** Starts a mission from a hello chip, a to-do or the composer: a pass for most, two questions first for dinner. */
internal fun AgentState.begin(key: String, text: String? = null, whenK: When = When.Now) {
    goPane(1)
    if (text != null) thread.add(Th.User(text))
    val where = if (whenK == When.Now) Dev.Phone else Dev.Cloud
    when (key) {
        "dinner" -> {
            people = 0
            minutes = 0
            thread.add(askCard(0))
        }
        "news" -> thread.add(Th.Pass(AgData.newsPass(whenK, where)))
        else -> thread.add(Th.Pass(AgData.clubPass(whenK, where)))
    }
}

internal fun AgentState.helloChip(i: Int) {
    val item = today.firstOrNull { it.mission == HELLO_KEYS.getOrNull(i) }
    begin(HELLO_KEYS.getOrElse(i) { "club" }, "“${item?.title ?: "This"}” — I'll hand it over")
}

internal fun AgentState.noteChip(label: String) {
    when (label) {
        "Join One Plate Club" -> begin("club", label)
        "Pick tonight's dinner" -> begin("dinner", label)
        "Dawn News summary" -> begin("news", label)
        "See schedules" -> { msScroll = "sched"; goPane(2) }
    }
}

internal fun AgentState.delegate(item: TodayItem) {
    val key = item.mission ?: return
    begin(key, "“${item.title}” — I'll hand it over")
}

internal fun AgentState.answerAsk(label: String) {
    val ask = thread.lastOrNull() as? Th.Ask ?: return
    val value = QUESTIONS[ask.idx].second.firstOrNull { it.first == label }?.second ?: 0
    thread.removeAt(thread.lastIndex)
    thread.add(Th.User(label))
    if (ask.idx == 0) people = value else minutes = value
    if (ask.idx + 1 < QUESTIONS.size) {
        thread.add(askCard(ask.idx + 1))
    } else {
        val who = "$people ${if (people == 1) "person" else "people"}"
        thread.add(Th.Pass(AgData.dinnerPass(if (minutes in 1..98) "$who · under $minutes min" else who)))
    }
}

/** What the composer does with a line of text. */
internal fun AgentState.submit(text: String) {
    val t = text.trim()
    if (t.isEmpty()) return
    goPane(1)
    val low = t.lowercase()
    val whenK = when {
        listOf("every", "daily", "each morning").any { it in low } -> When.Daily
        listOf("when it changes", "watch", "tell me if", "opens up").any { it in low } -> When.Watch
        listOf("later", "this evening").any { it in low } -> When.Later
        else -> When.Now
    }
    when {
        "dinner" in low || "menu" in low -> begin("dinner", t, whenK)
        "club" in low || "sign me" in low || "join" in low -> begin("club", t, whenK)
        "news" in low || "summar" in low || "article" in low -> begin("news", t, whenK)
        else -> {
            thread.add(Th.User(t))
            when {
                "memor" in low || "remember" in low -> {
                    thread.add(Th.Note("These are the memories I use. You can turn them off or make me forget them."))
                    sheet = SheetKind.Memory
                }
                "connect" in low || "permission" in low || "app" in low -> {
                    thread.add(Th.Note("Here's the connection map, bigger."))
                    xray = true
                }
                "today" in low || "plan" in low || "to-do" in low -> {
                    thread.add(Th.Note("Here's what's on for today."))
                    goPane(0)
                }
                else -> thread.add(Th.Note("I can't take that on yet. Here's what I can hand over right now.", listOf("Join One Plate Club", "Pick tonight's dinner", "Dawn News summary")))
            }
        }
    }
}

private fun missionFor(s: PassSpec, n: Int): Mission {
    val steps = when (s.key) { "news" -> AgData.newsSteps; "dinner" -> AgData.dinnerSteps; else -> AgData.clubSteps }
    val use = when (s.key) { "news" -> listOf("web", "sum"); "dinner" -> listOf("web", "pick", "mem:spice", "mem:quick"); else -> listOf("web", "form", "mem:id") }
    return Mission("m$n", s.title, MState.Running, steps, 1, s.phases, listOf(s.site), use, device = s.where, key = s.key)
}

/** The slide at the bottom of a pass: now starts the mission, later or watch puts it on the schedule. */
internal fun AgentState.startPass(idx: Int) {
    val th = thread.getOrNull(idx) as? Th.Pass ?: return
    val s = th.spec
    if (s.whenK == When.Now) {
        val m = missionFor(s, missions.size + 1)
        missions.add(m)
        thread[idx] = Th.Live(m)
        toast("Handed off", "I'll stop and ask before anything that can't be undone")
    } else {
        val rule = when (s.whenK) { When.Daily -> "Every day 08:30"; When.Later -> "Today 18:00"; else -> "When it changes" }
        val next = when (s.whenK) { When.Daily -> "Tomorrow 08:30"; When.Later -> "Today 18:00"; else -> "Checks once a day" }
        sched.add(0, Sched("s${sched.size + 1}", s.title, rule, s.whenK == When.Watch, s.where, true, next, "Not yet"))
        thread[idx] = Th.Note(
            if (s.whenK == When.Watch) "Watching now. I'll tell you when it changes." else "Scheduled. I'll start at ${rule.lowercase()} and tell you if I need you.",
            listOf("See schedules"),
        )
        toast(if (s.whenK == When.Watch) "Started watching" else "Scheduled", rule)
    }
}

internal fun AgentState.cancelPass(idx: Int) {
    if (idx in thread.indices && thread[idx] is Th.Pass) thread.removeAt(idx)
}

// ---------------------------------------------------------------- the connection map

internal fun AgentState.cutNode(id: String) {
    val n = node(id)
    if (!n.on) return
    setNode(id, false)
    toast(
        "Disconnected ${n.name}",
        if (n.kind == NodeKind.Web) "Without the web, new missions can't start" else "This app is now hidden from Sid",
        "Reconnect",
    ) { setNode(id, true) }
}

internal fun AgentState.connectNode(id: String) {
    val n = node(id)
    if (n.on) return
    setNode(id, true, perm = 0)
    toast("Connected ${n.name}", "At first I can only read", "Permissions") { sheet = SheetKind.Node(id) }
}

internal fun AgentState.cutLink(key: String) {
    if (key in cut) return
    cut.add(key)
    toast("Cut the link between two stars", "", "Reconnect") { cut.remove(key) }
}

// ---------------------------------------------------------------- missions

internal fun AgentState.approve(m: Mission) {
    update(m.id) {
        it.copy(
            state = MState.Done, done = it.stepCount, confirm = null, ago = "just now",
            res = Res.Rows("You're signed up", listOf("Confirmation no." to "SAMPLE-0042", "Name" to AgData.PERSON_FULL, "Party size" to "2 people")),
        )
    }
    toast("Submitted", "Confirmation SAMPLE-0042")
}

internal fun AgentState.pick(m: Mission, o: Opt) {
    update(m.id) { it.copy(state = MState.Running, done = 4, options = emptyList(), optBody = "") }
    toast("Going with “${o.label}”", "I'll write up the shopping list next")
}

internal fun AgentState.drop(m: Mission) {
    missions.removeAll { it.id == m.id }
    toast("Dropped", m.title)
}

internal fun AgentState.retry(m: Mission) {
    update(m.id) { it.copy(state = MState.Running, err = null) }
    toast("Trying again", m.title)
}

internal fun AgentState.reconnect(m: Mission) {
    val id = m.err?.node ?: return
    connectNode(id)
    update(m.id) { it.copy(state = MState.Running, err = null) }
}

internal fun AgentState.pause(m: Mission) = update(m.id) { it.copy(state = MState.Paused, stepWait = false, note = "Paused") }

internal fun AgentState.resume(m: Mission) = update(m.id) { it.copy(state = MState.Running, stepWait = false, note = "") }

internal fun AgentState.stop(m: Mission) {
    update(m.id) { it.copy(state = MState.Stopped, ago = "just now") }
    toast("Stopped", "What was done stays as it was")
}

internal fun AgentState.startNow(m: Mission) = update(m.id) { it.copy(state = MState.Running, queueNote = "") }

internal fun AgentState.toggleSched(id: String) {
    val i = sched.indexOfFirst { it.id == id }
    if (i < 0) return
    sched[i] = sched[i].copy(on = !sched[i].on)
    toast(if (sched[i].on) "Turned back on" else "Paused for now", sched[i].title)
}

internal fun AgentState.deleteSched(id: String) {
    val i = sched.indexOfFirst { it.id == id }
    if (i < 0) return
    val s = sched.removeAt(i)
    toast("Deleted", s.title, "Undo") { sched.add(i.coerceAtMost(sched.size), s) }
}

internal fun AgentState.runSched(s: Sched) {
    begin(if (s.title.contains("News")) "news" else "club", "“${s.title}” — run it now")
}

internal fun AgentState.toggleAuto(id: String) {
    val i = today.indexOfFirst { it.id == id }
    if (i < 0) return
    today[i] = today[i].copy(autoOn = !today[i].autoOn)
    toast(if (today[i].autoOn) "I'll do it on my own from tomorrow morning" else "Turned off automatic runs", if (today[i].autoOn) "You'll be told with a notification (concept demo)" else "")
}
