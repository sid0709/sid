import SwiftUI

// The small behaviours that make the demo feel alive: tapping a chip starts a pass, sliding it hands it off, a card
// answers, a star is cut. They only move values around AgentState; nothing here talks to the core or the harness.

private let QUESTIONS: [(String, [(String, Int)], String)] = [
    ("How many people?", [("1 person", 1), ("2 people", 2), ("4 people", 4)], "Using your memory “Weeknight dinners under 20 min”."),
    ("How long is okay?", [("Under 10 min", 10), ("Under 15 min", 15), ("Doesn't matter", 99)], "Your answers are only used for this mission."),
]

private let HELLO_KEYS = ["club", "dinner", "news"]

private func askCard(_ idx: Int) -> AgAsk {
    let q = QUESTIONS[idx]
    return AgAsk(q: q.0, opts: q.1.map { $0.0 }, idx: idx, total: QUESTIONS.count, hint: q.2)
}

extension AgentState {
    func goPane(_ i: Int) {
        withAnimation(.agEase(0.5)) { pane = min(2, max(0, i)) }
    }

    func update(_ id: String, _ f: (inout AgMission) -> Void) {
        guard let i = missions.firstIndex(where: { $0.id == id }) else { return }
        f(&missions[i])
    }

    func focusMission(_ id: String) {
        goPane(2)
        flashId = id
    }

    /// Starts a mission from a hello chip, a to-do or the composer: a pass for most, two questions first for dinner.
    func begin(_ key: String, text: String? = nil, whenK: AgWhen = .now) {
        goPane(1)
        withAnimation(.agEase(0.4)) {
            if let text { thread.append(.user(text)) }
            let where_: AgDev = whenK == .now ? .phone : .cloud
            switch key {
            case "dinner":
                people = 0
                minutes = 0
                thread.append(.ask(askCard(0)))
            case "news": thread.append(.pass(AgData.newsPass(whenK, where_)))
            default: thread.append(.pass(AgData.clubPass(whenK, where_)))
            }
        }
    }

    func helloChip(_ i: Int) {
        let key = HELLO_KEYS.indices.contains(i) ? HELLO_KEYS[i] : "club"
        let item = today.first { $0.mission == key }
        begin(key, text: "“\(item?.title ?? "This")” — I'll hand it over")
    }

    func noteChip(_ label: String) {
        switch label {
        case "Join One Plate Club": begin("club", text: label)
        case "Pick tonight's dinner": begin("dinner", text: label)
        case "Dawn News summary": begin("news", text: label)
        case "See schedules":
            msScroll = "sched"
            goPane(2)
        default: break
        }
    }

    func delegate(_ item: AgTodayItem) {
        guard let key = item.mission else { return }
        begin(key, text: "“\(item.title)” — I'll hand it over")
    }

    func answerAsk(_ label: String) {
        guard case .ask(let ask)? = thread.last else { return }
        let value = QUESTIONS[ask.idx].1.first { $0.0 == label }?.1 ?? 0
        withAnimation(.agEase(0.4)) {
            thread.removeLast()
            thread.append(.user(label))
            if ask.idx == 0 { people = value } else { minutes = value }
            if ask.idx + 1 < QUESTIONS.count {
                thread.append(.ask(askCard(ask.idx + 1)))
            } else {
                let who = "\(people) \(people == 1 ? "person" : "people")"
                thread.append(.pass(AgData.dinnerPass((1...98).contains(minutes) ? "\(who) · under \(minutes) min" : who)))
            }
        }
    }

    /// What the composer does with a line of text.
    func submit(_ text: String) {
        let t = text.trimmingCharacters(in: .whitespacesAndNewlines)
        if t.isEmpty { return }
        if hub != nil { liveSubmit(t); return }
        goPane(1)
        let low = t.lowercased()
        func has(_ words: [String]) -> Bool { words.contains { low.contains($0) } }
        let whenK: AgWhen
        if has(["every", "daily", "each morning"]) { whenK = .daily }
        else if has(["when it changes", "watch", "tell me if", "opens up"]) { whenK = .watch }
        else if has(["later", "this evening"]) { whenK = .later }
        else { whenK = .now }
        if has(["dinner", "menu"]) { begin("dinner", text: t, whenK: whenK); return }
        if has(["club", "sign me", "join"]) { begin("club", text: t, whenK: whenK); return }
        if has(["news", "summar", "article"]) { begin("news", text: t, whenK: whenK); return }
        withAnimation(.agEase(0.4)) {
            thread.append(.user(t))
            if has(["memor", "remember"]) {
                thread.append(.note("These are the memories I use. You can turn them off or make me forget them.", chips: []))
                sheet = .memory
            } else if has(["connect", "permission", "app"]) {
                thread.append(.note("Here's the connection map, bigger.", chips: []))
                xray = true
            } else if has(["today", "plan", "to-do"]) {
                thread.append(.note("Here's what's on for today.", chips: []))
                goPane(0)
            } else {
                thread.append(.note("I can't take that on yet. Here's what I can hand over right now.", chips: ["Join One Plate Club", "Pick tonight's dinner", "Dawn News summary"]))
            }
        }
    }

    private func missionFor(_ s: AgPassSpec, _ n: Int) -> AgMission {
        let steps: [String]
        let use: [String]
        switch s.key {
        case "news": steps = AgData.newsSteps; use = ["web", "sum"]
        case "dinner": steps = AgData.dinnerSteps; use = ["web", "pick", "mem:spice", "mem:quick"]
        default: steps = AgData.clubSteps; use = ["web", "form", "mem:id"]
        }
        return AgMission(id: "m\(n)", title: s.title, state: .running, labels: steps, done: 1, phases: s.phases, sites: [s.site], use: use, device: s.where_, key: s.key)
    }

    /// The slide at the bottom of a pass: now starts the mission, later or watch puts it on the schedule.
    func startPass(_ idx: Int) {
        guard thread.indices.contains(idx), case .pass(let s) = thread[idx] else { return }
        withAnimation(.agEase(0.4)) {
            if s.whenK == .now {
                let m = missionFor(s, missions.count + 1)
                missions.append(m)
                thread[idx] = .live(m)
                toast("Handed off", sub: "I'll stop and ask before anything that can't be undone")
            } else {
                let rule = s.whenK == .daily ? "Every day 08:30" : (s.whenK == .later ? "Today 18:00" : "When it changes")
                let next = s.whenK == .daily ? "Tomorrow 08:30" : (s.whenK == .later ? "Today 18:00" : "Checks once a day")
                sched.insert(AgSched(id: "s\(sched.count + 1)", title: s.title, rule: rule, watch: s.whenK == .watch, where_: s.where_, on: true, next: next, last: "Not yet"), at: 0)
                thread[idx] = .note(
                    s.whenK == .watch ? "Watching now. I'll tell you when it changes." : "Scheduled. I'll start at \(rule.lowercased()) and tell you if I need you.",
                    chips: ["See schedules"]
                )
                toast(s.whenK == .watch ? "Started watching" : "Scheduled", sub: rule)
            }
        }
    }

    func cancelPass(_ idx: Int) {
        guard thread.indices.contains(idx), case .pass = thread[idx] else { return }
        withAnimation(.agEase(0.4)) { _ = thread.remove(at: idx) }
    }

    // MARK: the connection map

    func cutNode(_ id: String) {
        let n = node(id)
        if !n.on { return }
        setNode(id, on: false)
        toast("Disconnected \(n.name)", sub: n.kind == .web ? "Without the web, new missions can't start" : "This app is now hidden from Sid", label: "Reconnect") { [weak self] in
            self?.setNode(id, on: true)
        }
    }

    func connectNode(_ id: String) {
        let n = node(id)
        if n.on { return }
        setNode(id, on: true, perm: 0)
        toast("Connected \(n.name)", sub: "At first I can only read", label: "Permissions") { [weak self] in self?.sheet = .node(id) }
    }

    func cutLink(_ key: String) {
        if cut.contains(key) { return }
        cut.append(key)
        toast("Cut the link between two stars", label: "Reconnect") { [weak self] in self?.cut.removeAll { $0 == key } }
    }

    // MARK: missions

    func approve(_ m: AgMission) {
        if hub != nil { liveApprove(m); return }
        update(m.id) {
            $0.state = .done
            $0.done = $0.stepCount
            $0.confirm = nil
            $0.ago = "just now"
            $0.res = .rows(title: "You're signed up", rows: [("Confirmation no.", "SAMPLE-0042"), ("Name", AgData.personFull), ("Party size", "2 people")])
        }
        toast("Submitted", sub: "Confirmation SAMPLE-0042")
    }

    func pick(_ m: AgMission, _ o: AgOpt) {
        if hub != nil { livePick(m, o); return }
        update(m.id) { $0.state = .running; $0.done = 4; $0.options = []; $0.optBody = "" }
        toast("Going with “\(o.label)”", sub: "I'll write up the shopping list next")
    }

    func drop(_ m: AgMission) {
        if hub != nil { liveDrop(m); return }
        withAnimation(.agEase(0.4)) { missions.removeAll { $0.id == m.id } }
        toast("Dropped", sub: m.title)
    }

    func retry(_ m: AgMission) {
        if hub != nil { liveRetry(m); return }
        update(m.id) { $0.state = .running; $0.err = nil }
        toast("Trying again", sub: m.title)
    }

    func reconnect(_ m: AgMission) {
        guard let id = m.err?.node else { return }
        connectNode(id)
        update(m.id) { $0.state = .running; $0.err = nil }
    }

    func pause(_ m: AgMission) {
        if hub != nil {
            toast("Pausing comes later", sub: "Stop ends the run, and what it did stays")
            return
        }
        update(m.id) { $0.state = .paused; $0.stepWait = false; $0.note = "Paused" }
    }

    func resume(_ m: AgMission) {
        if hub != nil { liveResume(m); return }
        update(m.id) { $0.state = .running; $0.stepWait = false; $0.note = "" }
    }

    /// Clears a finished mission off the record.
    func clear(_ m: AgMission) {
        if hub != nil { dropped.insert(m.id) }
        missions.removeAll { $0.id == m.id }
    }

    func stop(_ m: AgMission) {
        if hub != nil { liveStop(m); return }
        update(m.id) { $0.state = .stopped; $0.ago = "just now" }
        toast("Stopped", sub: "What was done stays as it was")
    }

    func startNow(_ m: AgMission) { update(m.id) { $0.state = .running; $0.queueNote = "" } }

    func toggleSched(_ id: String) {
        guard let i = sched.firstIndex(where: { $0.id == id }) else { return }
        sched[i].on.toggle()
        toast(sched[i].on ? "Turned back on" : "Paused for now", sub: sched[i].title)
    }

    func deleteSched(_ id: String) {
        guard let i = sched.firstIndex(where: { $0.id == id }) else { return }
        let s = sched.remove(at: i)
        toast("Deleted", sub: s.title, label: "Undo") { [weak self] in
            guard let self else { return }
            self.sched.insert(s, at: min(i, self.sched.count))
        }
    }

    func runSched(_ s: AgSched) {
        begin(s.title.contains("News") ? "news" : "club", text: "“\(s.title)” — run it now")
    }

    func toggleAuto(_ id: String) {
        guard let i = today.firstIndex(where: { $0.id == id }) else { return }
        today[i].autoOn.toggle()
        toast(today[i].autoOn ? "I'll do it on my own from tomorrow morning" : "Turned off automatic runs",
              sub: today[i].autoOn ? "You'll be told with a notification (concept demo)" : "")
    }
}
