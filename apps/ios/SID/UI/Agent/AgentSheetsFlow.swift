import SwiftUI

// The sheets about running a mission: when and where, and the record of what it did.

private struct WhenOpt {
    let k: AgWhen
    let title: String
    let sub: String
    let icon: String
}

private struct WhereOpt {
    let k: AgDev
    let title: String
    let sub: String
    let extra: String
    let icon: String
}

private let WHENS = [
    WhenOpt(k: .now, title: "Start now", sub: "Starts as soon as possible", icon: "bolt"),
    WhenOpt(k: .later, title: "Later", sub: "Starts today at 18:00", icon: "clock"),
    WhenOpt(k: .daily, title: "Every day", sub: "Starts every day at 08:30", icon: "reload"),
    WhenOpt(k: .watch, title: "Tell me when it changes", sub: "Checks once a day and tells you when it changes", icon: "eye"),
]

private let WHERES = [
    WhereOpt(k: .phone, title: "This phone", sub: "Fastest while you're watching", extra: "It may stop if the phone screen turns off", icon: "phone"),
    WhereOpt(k: .mac, title: "Mac", sub: "MacBook Pro · connected", extra: "Work happens on the Mac, your phone only gets requests to confirm", icon: "desktop"),
    WhereOpt(k: .cloud, title: "Server", sub: "Keeps going if you turn the phone off", extra: "Sites that need a login are hard", icon: "cloud"),
]

struct WhereSheet: View {
    @ObservedObject var st: AgentState
    let threadIndex: Int
    let mission: AgMission?

    init(st: AgentState, threadIndex: Int, mission: AgMission?) {
        self.st = st
        self.threadIndex = threadIndex
        self.mission = mission
    }

    var body: some View {
        if let m = mission {
            HandoffBody(st: st, m0: m)
        } else {
            PassBody(st: st, idx: threadIndex)
        }
    }
}

private struct PassBody: View {
    @ObservedObject var st: AgentState
    let idx: Int

    private var spec: AgPassSpec? {
        if st.thread.indices.contains(idx), case .pass(let s) = st.thread[idx] { return s }
        return nil
    }

    var body: some View {
        if let s = spec {
            ShTitle(title: "How should I take this on?", sub: s.title)
            ShGroup(title: "When") {
                VStack(alignment: .leading, spacing: 8) {
                    ForEach(WHENS, id: \.title) { w in
                        Rad(icon: w.icon, title: w.title, sub: w.sub, on: s.whenK == w.k, onClick: {
                            var n = s
                            n.whenK = w.k
                            if w.k != .now && s.where_ == .phone { n.where_ = .cloud }
                            st.thread[idx] = .pass(n)
                        })
                    }
                }
            }
            ShGroup(title: "Where") {
                VStack(alignment: .leading, spacing: 8) {
                    ForEach(WHERES, id: \.title) { w in
                        let dis = w.k == .phone && s.whenK != .now
                        Rad(
                            icon: w.icon, title: w.title, sub: w.sub, on: s.where_ == w.k,
                            onClick: {
                                if dis {
                                    st.toast("Scheduled and watching can't run on the phone", sub: "Use the Mac or a server")
                                } else {
                                    var n = s
                                    n.where_ = w.k
                                    st.thread[idx] = .pass(n)
                                }
                            },
                            extra: dis ? "Scheduled and watching can't run on the phone" : w.extra, dis: dis
                        )
                    }
                }
            }
            if s.where_ == .mac { MacMock(title: s.title) }
            NcBtns { NcBtn(label: "Done", onClick: { st.sheet = nil }, kind: .primary) }
        } else {
            Color.clear.frame(height: 0).onAppear { st.sheet = nil }
        }
    }
}

private struct HandoffBody: View {
    @ObservedObject var st: AgentState
    let m0: AgMission
    @State private var pick: AgDev

    init(st: AgentState, m0: AgMission) {
        self.st = st
        self.m0 = m0
        _pick = State(initialValue: (st.missions.first { $0.id == m0.id } ?? m0).device)
    }

    var body: some View {
        let m = st.missions.first { $0.id == m0.id } ?? m0
        ShTitle(title: "Where should it carry on?", sub: m.title)
        ShGroup(title: "Where") {
            VStack(alignment: .leading, spacing: 8) {
                ForEach(WHERES, id: \.title) { w in
                    Rad(icon: w.icon, title: w.title, sub: w.sub, on: pick == w.k, onClick: { pick = w.k }, extra: w.extra)
                }
            }
        }
        if pick == .mac { MacMock(title: m.title) }
        Fine(icon: "shield", text: "What's been done so far carries on as it is. Things that can't be undone are always asked first, wherever it runs.")
        NcBtns {
            NcBtn(label: "Move it here", onClick: { moveHere(m) }, kind: .primary)
            NcBtn(label: "Leave it", onClick: { st.sheet = nil })
        }
    }

    private func moveHere(_ m: AgMission) {
        let to = pick
        st.update(m.id) { $0.device = to }
        st.sheet = nil
        let msg: String
        switch to {
        case .phone: msg = "Carrying on on this phone"
        case .mac: msg = "Sid on your Mac carries on"
        case .cloud: msg = "Carrying on on a server"
        }
        st.toast(msg, sub: "Your phone only gets requests to confirm (concept demo)")
    }
}

/// `.mac-mock`: a tiny picture of Sid's window on the Mac, so "run it on the Mac" has a face.
private struct MacMock: View {
    let title: String

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 14)
        VStack(spacing: 0) {
            titleBar
            HStack(alignment: .top, spacing: 0) {
                sidebar
                main
            }
            .frame(minHeight: 92, alignment: .top)
        }
        .frame(maxWidth: .infinity)
        .clipShape(shape)
        .background(shape.fill(Color(hex: 0x0B1226)).agShadow(Color.black.opacity(0.4), blur: 24, y: 10))
        .overlay(shape.strokeBorder(rgba(143, 173, 255, 0.25), lineWidth: 1))
    }

    private var titleBar: some View {
        HStack(spacing: 5) {
            ForEach([0xFF6B5E, 0xFFBD2E, 0x27C93F], id: \.self) { c in Dot(color: Color(hex: UInt32(c)), size: 8) }
            AgText("Sid · MacBook Pro", size: 10.5, color: Ag.muted, lh: 1.2).padding(.leading, 3)
            Spacer(minLength: 0)
        }
        .padding(.horizontal, 10)
        .frame(maxWidth: .infinity)
        .frame(height: 24)
        .background(Color(hex: 0x141C32))
    }

    private var sidebar: some View {
        VStack(spacing: 8) {
            SidMark(width: 12, tint: Ag.accent)
            ForEach(0..<3, id: \.self) { i in
                RoundedRectangle(cornerRadius: 3)
                    .fill(i == 0 ? Color(hex: 0x5584FB) : rgba(255, 255, 255, 0.12))
                    .frame(width: 18, height: 6)
            }
        }
        .padding(.vertical, 10)
        .frame(width: 44)
        .background(Color(hex: 0x0E1630))
    }

    private var main: some View {
        VStack(alignment: .leading, spacing: 7) {
            AgText(title, size: 12.5, weight: 700, lh: 1.3, maxLines: 1)
            HStack(spacing: 6) {
                ForEach(0..<5, id: \.self) { i in bar(i) }
            }
            AgText(AgData.macNote, size: 10.5, color: Ag.muted, lh: 1.4)
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 10)
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    @ViewBuilder private func bar(_ i: Int) -> some View {
        let r = RoundedRectangle(cornerRadius: 3)
        if i < 2 {
            r.fill(Color(hex: 0x5584FB)).frame(height: 5)
        } else if i == 2 {
            r.fill(LinearGradient(colors: [Color(hex: 0x5584FB), Color(hex: 0x53D2F0)], startPoint: .leading, endPoint: .trailing)).frame(height: 5)
        } else {
            r.fill(rgba(255, 255, 255, 0.12)).frame(height: 5)
        }
    }
}

// MARK: - a mission's record

private struct MdSection<Content: View>: View {
    let title: String
    let content: () -> Content

    init(title: String, @ViewBuilder content: @escaping () -> Content) {
        self.title = title
        self.content = content
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            AgText(title, size: 12.5, weight: 700, color: Ag.muted, lh: 1.3, ls: 0.04)
            content()
        }
    }
}

struct DetailSheet: View {
    @ObservedObject var st: AgentState
    let m0: AgMission

    init(st: AgentState, m0: AgMission) {
        self.st = st
        self.m0 = m0
    }

    var body: some View {
        let m = st.missions.first { $0.id == m0.id } ?? m0
        let status = stateChip(m.state, stepWait: false).0
        ShTitle(title: m.title, sub: [status, m.ago, devLabel(m)].filter { !$0.isEmpty }.joined(separator: " · "))
        RouteStrip(phases: m.phases, step: { m.step($0) }, state: m.state)
        MdSection(title: "Places seen") {
            VStack(alignment: .leading, spacing: 6) {
                ForEach(m.sites, id: \.self) { host in
                    HStack(spacing: 10) {
                        AgIcon("globe", size: 18, tint: Ag.accent)
                        VStack(alignment: .leading, spacing: 0) {
                            AgText(host, size: 14, lh: 1.3)
                            AgText("Opened in an agent tab", size: 12, color: Ag.muted, lh: 1.3)
                        }
                        Spacer(minLength: 0)
                    }
                    .padding(.horizontal, 12)
                    .padding(.vertical, 10)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .background(RoundedRectangle(cornerRadius: 14).fill(rgba(255, 255, 255, 0.05)))
                }
            }
        }
        MdSection(title: "What was done \(min(m.done, m.stepCount))/\(m.stepCount)") { steps(m) }
        MdSection(title: "What it used") {
            AgFlow(hSpacing: 8, vSpacing: 8) {
                ForEach(Array(used(m).enumerated()), id: \.offset) { _, name in PlainChip(text: name) }
            }
        }
        MdSection(title: "What it left behind") {
            HStack(alignment: .top, spacing: 10) {
                AgIcon("shield", size: 18, tint: Ag.ok).padding(.top, 1)
                AgText("\(trace(m))\nYour own tabs were left alone.", size: 13.5, color: Ag.softText, lh: 1.5)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
        }
        NcBtns { NcBtn(label: "Close", onClick: { st.sheet = nil }) }
    }

    /// The steps with a tick, a spinner or an empty ring in front of each.
    private func steps(_ m: AgMission) -> some View {
        VStack(alignment: .leading, spacing: 5) {
            ForEach(Array(m.labels.enumerated()), id: \.offset) { i, label in
                let s = m.step(i)
                HStack(spacing: 9) {
                    mark(s)
                    AgText(label, size: 13.5, weight: s == .doing ? 650 : 400, color: s == .doing ? Ag.ink : Ag.muted, lh: 1.35)
                }
            }
        }
        .padding(12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(RoundedRectangle(cornerRadius: 14).fill(rgba(255, 255, 255, 0.04)))
    }

    private func mark(_ s: AgStep) -> some View {
        ZStack {
            Circle().fill(s == .done ? Ag.brand : Color.clear)
            if s != .done { Circle().strokeBorder(Ag.line, lineWidth: 1.6) }
            switch s {
            case .done: AgIcon("check", size: 11, tint: .white, stroke: 3)
            case .doing: Spinner(color: Ag.brand, size: 12, stroke: 2)
            case .todo: EmptyView()
            }
        }
        .frame(width: 18, height: 18)
    }

    private func used(_ m: AgMission) -> [String] {
        m.use.compactMap { k in
            if k.hasPrefix("mem:") {
                let id = String(k.dropFirst(4))
                return st.mems.first { $0.id == id }?.text
            }
            return st.nodes.first { $0.id == k }?.name
        }
    }

    private func trace(_ m: AgMission) -> String {
        if m.key == "club" { return m.state == .done ? "Submitted once, after your OK · confirmation SAMPLE-0042" : "Nothing has been submitted yet" }
        return m.state == .done ? "Only read, nothing was changed" : "Nothing has changed yet"
    }
}
