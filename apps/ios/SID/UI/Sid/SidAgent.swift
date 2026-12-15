import Combine
import SwiftUI

/// A choice under one of Sid's questions: what the person answers by tapping it.
struct SidChoice: Identifiable {
    let id: String
    let label: String
    let intent: MobileIntent
}

/// Simple Sid on the agent (docs/agent-core.md H4.5): with a model key, what the person asks in a tab is a mission of the
/// harness's, one for each tab, run on that tab's page, and the mission's lines are the conversation. Without a key, Sid
/// answers from the page's text as before (`SidLocal`).
extension SidModel {
    /// The agent, made with the store the first time it is needed, and watched so that the sheet draws each change.
    private var agentHub: AgentHub? {
        guard let store else { return nil }
        let hub = AgentHub.shared(store: store)
        if agentWatch == nil {
            agentWatch = hub.$missions.sink { [weak self] _ in self?.objectWillChange.send() }
        }
        return hub
    }

    /// The tab's mission as the agent has it now; none for a tab Sid answered from the page.
    func agentMission(_ tab: UInt64) -> MobileMission? {
        guard let id = missionOf[tab] else { return nil }
        return agentHub?.missions[id]
    }

    /// Asks the agent in the tab's mission. False when the agent has no key, and Sid answers from the page instead.
    func askAgent(_ question: String, tab: UInt64, selection: SidSelection?) -> Bool {
        guard AgentPrefs.shared.hasKey, let hub = agentHub else { return false }
        let mission = missionOf[tab] ?? hub.open()
        missionOf[tab] = mission
        hub.work(in: tab)
        // A question for a detail of the person's takes what is typed as its answer; anything else goes to the mission,
        // whose one rule decides what it is (`sid_harness::mission::intend`).
        if let detail = hub.missions[mission]?.asks.first(where: { ask in
            if case .open = ask.state, case .detail = ask.kind { return true }
            return false
        }) {
            hub.send(mission, .answer(ask: detail.id, answer: .detail(text: question, private: false)))
            return true
        }
        let picked = selection.map(\.text).flatMap { $0.isEmpty ? nil : $0 }
        hub.send(mission, .type(text: picked.map { "\(question)\n\n\($0)" } ?? question))
        return true
    }

    /// The person tapped a choice under a question.
    /// An answer to a question's card: one of its answers, or the person's own words.
    func answer(_ ask: MobileAskId, _ text: String) {
        guard let tab = tabId, let mission = missionOf[tab] else { return }
        agentHub?.send(mission, .answer(ask: ask, answer: .text(text: text)))
    }

    func choose(_ choice: SidChoice) {
        guard let tab = tabId, let mission = missionOf[tab] else { return }
        agentHub?.send(mission, choice.intent)
        // The person who takes the tab over has the page: the sheet makes way.
        if case .takeOver = choice.intent { open = false }
    }

    /// Whether the tab's mission has a run going on.
    var agentRunning: Bool {
        guard let mission = tabId.flatMap(agentMission) else { return false }
        if case .idle = mission.run { return false }
        return true
    }

    func stopAgent() {
        guard let tab = tabId, let mission = missionOf[tab] else { return }
        agentHub?.send(mission, .stop)
    }

    /// A mission's lines as the conversation shows them: what the person said, what Sid answered (with the pages it drew
    /// on as points), the questions with their choices, and while the run goes on, the line of what it does.
    func conversation(_ mission: MobileMission) -> [SidMessage] {
        var out: [SidMessage] = []
        var doing: String?
        for (n, line) in mission.lines.enumerated() {
            switch line {
            case .person(let text):
                out.append(Self.said(n, text, role: .user))
                doing = nil
            case .step(let text), .note(let text, _):
                doing = text
            case .sid(let text):
                out.append(Self.said(n, text, role: .sid))
                doing = nil
            case .sources(let sources):
                if let last = out.indices.last, out[last].role == .sid {
                    out[last].points += sources.map { $0.label.isEmpty ? $0.url : $0.label }
                    out[last].shownCount = out[last].full.count
                }
            case .ask(let ask):
                if let card = mission.asks.first(where: { $0.id == ask }) { out.append(Self.question(n, card)) }
            case .fact(let question):
                let open = mission.facts.first { $0.question == question }?.answered == nil
                let choices = open ? [
                    SidChoice(id: "\(n)-yes", label: t("sid_agent_yes"), intent: .fact(question: question, yes: true)),
                    SidChoice(id: "\(n)-no", label: t("sid_agent_no"), intent: .fact(question: question, yes: false)),
                ] : []
                out.append(Self.said(n, question, role: .sid, choices: choices))
            case .resource, .draft, .picture, .offer, .took:
                break
            }
        }
        switch mission.run {
        case .working where mission.taken:
            // The person has the tab (docs/full-agent-harness.md §11 W4b): the run waits for it back.
            out.append(Self.said(
                mission.lines.count, t("sid_agent_taken"), role: .sid,
                choices: [SidChoice(id: "give-back", label: t("sid_agent_give_back"), intent: .giveBack)]))
        case .working:
            var live = Self.said(
                mission.lines.count, mission.status ?? doing ?? t("sid_agent_working"), role: .sid,
                choices: [SidChoice(id: "take-over", label: t("sid_agent_take_over"), intent: .takeOver)])
            live.live = true
            out.append(live)
        case .handoff(let message):
            out.append(Self.said(
                mission.lines.count, message, role: .sid,
                choices: [SidChoice(id: "handoff", label: t("sid_agent_continue"), intent: .continue)]))
        case .idle, .awaiting:
            break
        }
        return out
    }

    /// A question of the run, with the choices that answer it while it is open.
    private static func question(_ n: Int, _ ask: MobileAsk) -> SidMessage {
        var choices: [SidChoice] = []
        var text = ask.text
        switch ask.state {
        case .open:
            switch ask.kind {
            case .reply where !ask.options.isEmpty:
                var message = said(n, text, role: .sid)
                message.card = ask.options.map(CardChoice.init)
                message.why = ask.why
                message.ask = ask.id
                return message
            case .reply:
                break
            case .permission, .toolPermission:
                choices = [
                    SidChoice(
                        id: "\(n)-allow", label: t("common_allow"),
                        intent: .answer(ask: ask.id, answer: .decision(allow: true, said: t("common_allow")))),
                    SidChoice(
                        id: "\(n)-deny", label: t("sid_agent_deny"),
                        intent: .answer(ask: ask.id, answer: .decision(allow: false, said: t("sid_agent_deny")))),
                ]
            case .private:
                choices = [SidChoice(id: "\(n)-done", label: t("sid_agent_done_on_page"), intent: .continue)]
            case .detail:
                text += " " + t("sid_agent_detail_hint")
                choices = [SidChoice(id: "\(n)-skip", label: t("sid_agent_skip"), intent: .skip(ask: ask.id))]
            }
        case .answered(let card):
            return said(n, text, role: .sid, points: [card])
        case .skipped, .closed:
            break
        }
        return said(n, text, role: .sid, choices: choices)
    }

    /// One line of the conversation, shown whole, with an id of its place in the mission so that it stays put as the
    /// mission grows.
    private static func said(
        _ n: Int, _ text: String, role: SidMessage.Role, points: [String] = [], choices: [SidChoice] = []
    ) -> SidMessage {
        let id = UUID(uuidString: String(format: "5A1D0000-0000-4000-8000-%012X", n)) ?? UUID()
        var message = SidMessage(id: id, role: role, text: text, points: points)
        message.shownCount = message.full.count
        message.choices = choices
        return message
    }
}
