import SwiftUI

// The cards of the missions pane that are not waiting for the person: running, queued, scheduled, finished.

/// Text a finished mission can be found by in the record search.
func resText(_ res: AgRes?) -> String {
    switch res {
    case .rows(let title, let rows)?: return title + " " + rows.map { $0.0 + " " + $0.1 }.joined(separator: " ")
    case .items(let title, let items)?: return title + " " + items.joined(separator: " ")
    case .summary(let lines, let source)?: return lines.joined(separator: " ") + " " + source
    case nil: return ""
    }
}

/// `.hands`: the little window on what the mission is doing. Remote and queued missions have an icon instead of a page.
private struct Hands: View {
    let m: AgMission

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 12)
        Group {
            if m.state == .queued {
                icon("clock", shape)
            } else if m.device != .phone {
                icon(m.device == .mac ? "desktop" : "cloud", shape)
            } else {
                page(shape)
            }
        }
        .frame(width: 96, height: 68)
        .clipShape(shape)
    }

    private func icon(_ name: String, _ shape: RoundedRectangle) -> some View {
        AgIcon(name, size: 26, tint: Ag.accent)
            .frame(width: 96, height: 68)
            .background(shape.fill(rgba(255, 255, 255, 0.05)))
            .overlay(shape.strokeBorder(Ag.line, lineWidth: 1))
    }

    /// A page on this phone: three grey bars that breathe (1 -> .5 in 700 ms, ease in and out, back and forth).
    private func page(_ shape: RoundedRectangle) -> some View {
        TimelineView(.animation) { tl in
            let a = 1 - 0.5 * AgLoop.reverse(tl.date.timeIntervalSinceReferenceDate, 0.7)
            VStack(alignment: .leading, spacing: 7) {
                bar(0.7, 14, a)
                bar(1, 8, a)
                bar(0.5, 8, a)
            }
            .padding(9)
            .frame(width: 96, height: 68, alignment: .topLeading)
            .background(shape.fill(Color(hex: 0x0B0F16)))
            .overlay(shape.strokeBorder(rgba(255, 255, 255, 0.10), lineWidth: 1))
        }
    }

    /// A bar of [f] of the page's inner width (96 less 2 x 9 of padding).
    private func bar(_ f: CGFloat, _ h: CGFloat, _ a: Double) -> some View {
        RoundedRectangle(cornerRadius: 4).fill(Color(hex: 0x2A3347)).frame(width: 78 * f, height: h).opacity(a)
    }
}

private func devIcon(_ d: AgDev) -> String {
    switch d {
    case .mac: return "desktop"
    case .cloud: return "cloud"
    case .phone: return "phone"
    }
}

/// A live mission's tab as its run's last look saw it (docs/full-agent-harness.md §11 W4), and the way to the tab itself:
/// the agent works in the tab in front, so the browser shows it once the home closes.
struct MissionPreview: View {
    let image: UIImage
    let onOpen: () -> Void

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 14)
        Image(uiImage: image)
            .resizable()
            .aspectRatio(16 / 10, contentMode: .fill)
            .frame(maxWidth: .infinity)
            .clipShape(shape)
            .overlay(shape.strokeBorder(Ag.line, lineWidth: 1))
            .overlay(alignment: .bottomTrailing) {
                AgText("See tab ↗", size: 12.5, weight: 700, color: Ag.ink, lh: 1.2)
                    .padding(.horizontal, 10)
                    .frame(height: 28)
                    .background(Capsule().fill(Color.black.opacity(0.55)))
                    .padding(8)
            }
            .contentShape(shape)
            .onTapGesture(perform: onOpen)
            .accessibilityElement()
            .accessibilityLabel("See tab")
            .accessibilityAddTraits(.isButton)
    }
}

struct RunCard: View {
    let st: AgentState
    let m: AgMission

    private var label: String {
        switch m.state {
        case .queued: return m.queueNote.isEmpty ? "I'll start when the one before it finishes" : m.queueNote
        case .paused: return m.note.isEmpty ? "Paused" : m.note
        default:
            if m.taken { return "You have the tab" }
            return m.current.isEmpty ? "Getting ready" : m.current
        }
    }

    private var sub: String {
        if m.state == .queued { return "I'll tell you when it's your turn" }
        if m.taken { return "Sid waits until you give it back" }
        // A live mission works in the tab that was in front when it started.
        if st.hub != nil { return (m.sites.first.map { "\($0) · " } ?? "") + "Working in the tab you had in front" }
        switch m.device {
        case .mac: return "Working on MacBook Pro · your phone only gets requests to confirm"
        case .cloud: return "Working on a server · keeps going if you turn your phone off"
        case .phone: return (m.sites.first.map { "\($0) · " } ?? "") + "A new agent tab · your tabs stay as they are"
        }
    }

    var body: some View {
        let remote = m.device != .phone
        let (txt, bg, fg) = stateChip(m.state, stepWait: m.stepWait)
        MsCard(st: st, id: m.id) {
            MsHeader {
                StatusChip(txt + (m.state == .queued ? "" : " \(m.done)/\(m.stepCount)"), bg: bg, fg: fg, dot: m.state == .running)
            } right: {
                HStack(spacing: 5) {
                    AgIcon(devIcon(m.device), size: 14, tint: Ag.muted)
                    AgText(devLabel(m), size: 12, color: Ag.muted, lh: 1.3)
                }
            }
            AgText(m.title, size: 17, weight: 700, lh: 1.35, ls: -0.015)
            RouteStrip(phases: m.phases, step: { m.step($0) }, state: m.state)
            if let preview = m.preview { MissionPreview(image: preview) { st.exit?() } }
            HStack(spacing: 12) {
                Hands(m: m)
                VStack(alignment: .leading, spacing: 3) {
                    HStack(spacing: 8) {
                        if m.state == .running { Spinner() }
                        AgText(label, size: 14, weight: 700, lh: 1.35)
                    }
                    AgText(sub, size: 12, color: Ag.muted, lh: 1.4)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            AgFlow(hSpacing: 8, vSpacing: 8) {
                switch m.state {
                case .queued:
                    AgBtn("Start now", kind: .primary, icon: "play") { st.startNow(m) }
                    AgBtn("Cancel", kind: .danger) { st.drop(m) }
                case .running:
                    // The live home shows only what a run does: pausing, moving it and its record are the design's.
                    if st.hub == nil { AgBtn("Pause", icon: "pause") { st.pause(m) } }
                    // The person's hand on the run's tab (docs/full-agent-harness.md §11 W4b).
                    if st.hub != nil {
                        if m.taken {
                            AgBtn("Give back to Sid", kind: .primary) { st.liveGiveBack(m) }
                        } else {
                            AgBtn("Take over") { st.liveTakeOver(m) }
                        }
                    }
                    AgBtn("Stop", kind: .danger, icon: "stop") { st.stop(m) }
                    if st.hub == nil {
                        if !remote { AgBtn("See tab") { st.toast("Opening the agent tab", sub: m.sites.first ?? "") } }
                        AgBtn(remote ? "Where to run" : "To Mac", icon: "desktop") { st.sheet = .where_(threadIndex: -1, mission: m) }
                        AgBtn("Record") { st.sheet = .detail(m) }
                    }
                case .paused:
                    AgBtn(m.stepWait ? "Next step" : "Continue", kind: .primary, icon: "play") { st.resume(m) }
                    AgBtn("Stop", kind: .danger) { st.stop(m) }
                    AgBtn("See tab") { st.toast("Opening the agent tab", sub: m.sites.first ?? "") }
                    AgBtn("Record") { st.sheet = .detail(m) }
                default:
                    EmptyView()
                }
            }
        }
    }
}

// MARK: - schedules and watches

struct SchedCard: View {
    let st: AgentState
    let s: AgSched

    var body: some View {
        MsCard(st: st, id: "sched-\(s.id)") {
            MsHeader {
                StatusChip(s.watch ? "Watching" : "Scheduled", bg: s.on ? rgba(85, 132, 251, 0.24) : rgba(255, 255, 255, 0.07),
                           fg: s.on ? Color(hex: 0xA9C0FF) : Ag.muted, icon: s.watch ? "eye" : "reload")
            } right: {
                AgText("\(s.rule) · \(WHERE_LABEL[s.where_] ?? "")", size: 12, color: Ag.muted, lh: 1.3, maxLines: 1)
            }
            AgText(s.title, size: 17, weight: 700, lh: 1.35, ls: -0.015)
            AgText("Next · \(s.next)\nLast · \(s.last)", size: 13.5, color: Ag.muted, lh: 1.5)
            HStack(spacing: 8) {
                AgSwitch(on: s.on) { _ in st.toggleSched(s.id) }
                AgBtn("Run now") { st.runSched(s) }
                AgBtn("Delete", kind: .danger) { st.deleteSched(s.id) }
            }
        }
        .opacity(s.on ? 1 : 0.62)
    }
}

// MARK: - finished

struct DoneCard: View {
    let st: AgentState
    let m: AgMission

    var body: some View {
        let (txt, bg, fg) = stateChip(m.state, stepWait: false)
        MsCard(st: st, id: m.id) {
            MsHeader {
                StatusChip(txt, bg: bg, fg: fg)
            } right: {
                AgText(m.ago, size: 12, color: Ag.muted, lh: 1.3)
            }
            AgText(m.title, size: 17, weight: 700, lh: 1.35, ls: -0.015)
            if let res = m.res {
                ResultView(res: res)
            } else {
                AgText("Stopped partway. What was done stays as it was.", size: 13.5, color: Ag.muted, lh: 1.5)
            }
            AgFlow(hSpacing: 8, vSpacing: 8) {
                if case .items? = m.res { AgBtn("Copy list", icon: "copy") { st.toast("Copied the list") } }
                if m.key == "club" && m.state == .done {
                    AgBtn("Cancel sign-up", icon: "undo") { st.toast("Asked the club to cancel", sub: "Concept demo: nothing was sent") }
                }
                if st.hub == nil { AgBtn("Record") { st.sheet = .detail(m) } }
                AgBtn("Clear") { st.clear(m) }
            }
        }
    }
}

struct HistCard: View {
    let st: AgentState
    let h: AgHist

    var body: some View {
        let (txt, bg, fg) = stateChip(.done, stepWait: false)
        MsCard(st: st, id: "hist-\(h.id)") {
            MsHeader {
                StatusChip(txt, bg: bg, fg: fg)
            } right: {
                AgText(h.whenText, size: 12, color: Ag.muted, lh: 1.3)
            }
            AgText(h.title, size: 17, weight: 700, lh: 1.35, ls: -0.015)
            AgText(h.res, size: 13.5, color: Ag.muted, lh: 1.5)
            if let undo = h.undo {
                AgFlow(hSpacing: 8, vSpacing: 8) {
                    AgBtn("Undo", icon: "undo") { st.toast("Undone", sub: undo) }
                }
            }
        }
    }
}
