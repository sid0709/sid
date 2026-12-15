import Combine
import SwiftUI

// The agent home on the agent itself (docs/agent-core.md H4.5.2): the composer starts a mission of the harness's
// (`AgentHub`), the missions pane and the Sid pane draw the missions as they go, and what the person does on a card is
// an intent of the mission's. The design's review screens keep their sample data (`AgentDemoView`); a long press on the
// home's "Agent" label still opens their index.

/// The agent home as the app opens it.
struct AgentLiveView: View {
    @StateObject private var st: AgentState
    let onClose: () -> Void
    @State private var demo = false

    init(hub: AgentHub, onClose: @escaping () -> Void) {
        _st = StateObject(wrappedValue: AgentState(scene: .home, hub: hub))
        self.onClose = onClose
    }

    var body: some View {
        ZStack {
            Ag.bg.ignoresSafeArea()
            AgentHome(st: st, onExit: onClose)
        }
        .environment(\.agOpenIndex, { demo = true })
        .preferredColorScheme(.dark)
        .fullScreenCover(isPresented: $demo) { AgentDemoView(onClose: { demo = false }) }
    }
}

/// What the live home says first.
let LIVE_HELLO = "Tell me what to do on the web. I work on the tab in front and ask you before anything that can't be undone."

extension AgMission {
    /// A mission of the agent's as the home's cards draw it. The design shows more than a run says (route stops,
    /// devices): a live mission fills what it can, its steps, what waits for the person, and how it ended.
    init(live mission: MobileMission) {
        let plan = mission.plan
        var steps = plan.isEmpty ? Self.steps(of: mission) : plan.map(\.title)
        if steps.isEmpty { steps = [mission.status ?? "Getting ready"] }
        self.init(
            id: mission.id, title: mission.title, state: .running, labels: steps, done: 0, phases: [],
            sites: Self.sites(of: mission), use: ["web"])
        done = plan.isEmpty ? max(0, steps.count - 1) : plan.filter { $0.state == .done }.count
        note = mission.status ?? ""
        taken = mission.taken
        ago = RelativeDateTimeFormatter().localizedString(
            for: Date(timeIntervalSince1970: TimeInterval(mission.updatedMs) / 1000), relativeTo: Date())
        switch mission.run {
        case .working:
            state = .running
            // A question that offers answers is the person's to settle while the run goes on with the recommended one.
            if let ask = mission.asks.last(where: { Self.choosing($0) }) {
                state = .needs
                runsOn = true
                choose(on: ask)
            }
        case .awaiting(let id):
            state = .needs
            if let ask = mission.asks.first(where: { $0.id == id }) { wait(on: ask) }
        case .handoff(let message):
            state = .needs
            confirm = AgConfirm(
                title: message, body: "Do it on the page, then carry on", site: sites.first ?? "", rows: [], notes: [],
                primary: "Continue", others: [("Stop", true)])
        case .idle:
            switch mission.ended {
            case .some(let ended) where ended.how == .done:
                state = .done
                done = stepCount
                res = .summary(lines: [ended.text], source: Self.sources(of: mission).first ?? "")
            case .some(let ended) where ended.how == .failed:
                state = .error
                err = AgErrInfo(
                    kind: .site, title: "Couldn't finish this", why: ended.text,
                    safe: "Nothing more was done after it stopped.", primary: "Try again")
            case .some:
                state = .stopped
            case .none:
                state = .running
            }
        }
    }

    /// An open question that offers answers.
    private static func choosing(_ ask: MobileAsk) -> Bool {
        guard case .open = ask.state, case .reply = ask.kind else { return false }
        return !ask.options.isEmpty
    }

    /// The card of a question that offers answers.
    private mutating func choose(on ask: MobileAsk) {
        self.ask = ask.id
        askText = ask.text
        why = ask.why
        card = ask.options.map(CardChoice.init)
    }

    /// What the card asks of the person while the run waits for its answer.
    private mutating func wait(on ask: MobileAsk) {
        switch ask.kind {
        case .reply where !ask.options.isEmpty:
            choose(on: ask)
        case .permission, .toolPermission:
            confirm = AgConfirm(
                title: ask.text, body: "", site: sites.first ?? "", rows: [], notes: [], primary: "Allow",
                others: [("Don't allow", true)])
        case .private:
            confirm = AgConfirm(
                title: ask.text, body: "Enter it on the page yourself, then carry on", site: sites.first ?? "", rows: [],
                notes: [], primary: "Continue", others: [("Stop", true)])
        case .reply, .detail:
            confirm = AgConfirm(
                title: ask.text, body: "Answer in the chat with Sid", site: sites.first ?? "", rows: [], notes: [],
                primary: "Answer in chat", others: [])
        }
    }

    /// The steps of the run going on, or of the last one: the lines of work since the person last spoke.
    private static func steps(of mission: MobileMission) -> [String] {
        var steps: [String] = []
        for line in mission.lines {
            switch line {
            case .person: steps = []
            case .step(let text): if steps.last != text { steps.append(text) }
            default: break
            }
        }
        return Array(steps.suffix(5))
    }

    /// The sites the mission drew on, by host.
    private static func sites(of mission: MobileMission) -> [String] {
        var hosts: [String] = []
        for line in mission.lines {
            let urls: [String]
            switch line {
            case .sources(let sources): urls = sources.map(\.url)
            case .draft(_, let url, _, _): urls = [url]
            default: urls = []
            }
            for host in urls.compactMap({ URL(string: $0)?.host }) where !hosts.contains(host) { hosts.append(host) }
        }
        return hosts
    }

    /// What the mission's last answer drew on, as the answer card names it.
    static func sources(of mission: MobileMission) -> [String] {
        for line in mission.lines.reversed() {
            if case .sources(let sources) = line { return sources.map { $0.label.isEmpty ? $0.url : $0.label } }
        }
        return []
    }
}

extension AgentState {
    /// The live home's missions: the kept ones taken up, and every change drawn as it comes.
    func startLive() {
        guard let hub else { return }
        liveIds = hub.kept(20).filter { hub.restore($0) }
        // `missions` is published before it changes: the home reads it again once it has.
        liveWatch = hub.$missions.sink { [weak self] _ in
            DispatchQueue.main.async { MainActor.assumeIsolated { self?.refreshLive() } }
        }
        previewWatch = hub.$previews.sink { [weak self] _ in
            DispatchQueue.main.async { MainActor.assumeIsolated { self?.refreshLive() } }
        }
        refreshLive()
    }

    /// Draws the live missions again: their cards, the live cards of the Sid pane, and the answer of each that ended.
    func refreshLive() {
        guard let hub else { return }
        missions = liveIds.filter { !dropped.contains($0) }.compactMap { hub.missions[$0] }.map { mission in
            var shown = AgMission(live: mission)
            shown.preview = hub.previews[mission.id]
            return shown
        }
        for (id, index) in liveCards {
            guard thread.indices.contains(index), let mission = hub.missions[id] else { continue }
            thread[index] = .live(AgMission(live: mission))
            if case .idle = mission.run, let ended = mission.ended, ended.how == .done,
               answered.insert("\(id)-\(mission.leg)").inserted {
                thread.append(.answer(text: ended.text, sources: AgMission.sources(of: mission), mode: "agent"))
            }
        }
    }

    /// What the composer does with a line of text: answers the question a mission waits on in words, or starts a mission.
    func liveSubmit(_ text: String) {
        guard let hub else { return }
        goPane(1)
        for id in liveIds {
            guard let mission = hub.missions[id], case .awaiting(let askId) = mission.run,
                  let ask = mission.asks.first(where: { $0.id == askId }) else { continue }
            switch ask.kind {
            case .detail:
                withAnimation(.agEase(0.4)) { thread.append(.user(text)) }
                hub.send(id, .answer(ask: askId, answer: .detail(text: text, private: false)))
                return
            case .reply where ask.options.isEmpty:
                withAnimation(.agEase(0.4)) { thread.append(.user(text)) }
                hub.send(id, .answer(ask: askId, answer: .text(text: text)))
                return
            default:
                continue
            }
        }
        let id = hub.start(text)
        liveIds.insert(id, at: 0)
        withAnimation(.agEase(0.4)) {
            thread.append(.user(text))
            if let mission = hub.missions[id] { thread.append(.live(AgMission(live: mission))) }
            liveCards[id] = thread.count - 1
        }
        refreshLive()
    }

    /// The slide of a card: allows what needs a decision, carries on after the person's part on the page, and sends a
    /// question for words to the chat.
    func liveApprove(_ m: AgMission) {
        guard let hub, let mission = hub.missions[m.id] else { return }
        switch mission.run {
        case .awaiting(let id):
            guard let ask = mission.asks.first(where: { $0.id == id }) else { return }
            switch ask.kind {
            case .permission, .toolPermission:
                hub.send(m.id, .answer(ask: id, answer: .decision(allow: true, said: "Allow")))
            case .private:
                hub.send(m.id, .continue)
            case .reply, .detail:
                goPane(1)
            }
        case .handoff:
            hub.send(m.id, .continue)
        case .working, .idle:
            break
        }
    }

    /// An answer to a mission's question card: one of its answers, or the person's own words.
    func liveAnswer(_ m: AgMission, _ text: String) {
        guard let hub, let ask = m.ask else { return }
        hub.send(m.id, .answer(ask: ask, answer: .text(text: text)))
    }

    func livePick(_ m: AgMission, _ o: AgOpt) {
        guard let hub, let mission = hub.missions[m.id], case .awaiting(let id) = mission.run else { return }
        hub.send(m.id, .answer(ask: id, answer: .text(text: o.label)))
    }

    func liveStop(_ m: AgMission) {
        hub?.send(m.id, .stop)
        toast("Stopped", sub: "What was done stays as it was")
    }

    func liveResume(_ m: AgMission) {
        hub?.send(m.id, .continue)
    }

    /// The person takes the mission's tab over (docs/full-agent-harness.md §11 W4b): the run waits, and the home
    /// closes onto the tab it works in.
    func liveTakeOver(_ m: AgMission) {
        hub?.send(m.id, .takeOver)
        exit?()
    }

    /// The person gives the tab back: the run looks at the page again and goes on.
    func liveGiveBack(_ m: AgMission) {
        hub?.send(m.id, .giveBack)
    }

    /// A card's danger button: a decision answered no, Stop while the person's part on the page waits (the mission
    /// stays, stopped), or the mission stopped and its card gone.
    func liveDrop(_ m: AgMission) {
        guard let hub else { return }
        switch hub.missions[m.id]?.run {
        case .awaiting(let id)?:
            switch hub.missions[m.id]?.asks.first(where: { $0.id == id })?.kind {
            case .permission?, .toolPermission?:
                hub.send(m.id, .answer(ask: id, answer: .decision(allow: false, said: "Don't allow")))
                return
            case .private?:
                liveStop(m)
                return
            default:
                break
            }
        case .handoff?:
            liveStop(m)
            return
        default:
            break
        }
        if hub.running(m.id) { hub.send(m.id, .stop) }
        dropped.insert(m.id)
        refreshLive()
        toast("Dropped", sub: m.title)
    }

    func liveRetry(_ m: AgMission) {
        hub?.send(m.id, .type(text: m.title))
        toast("Trying again", sub: m.title)
    }
}
