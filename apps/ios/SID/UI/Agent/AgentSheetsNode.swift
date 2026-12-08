import SwiftUI

// The sheets about what Sid is connected to and what it remembers.

private let APP_PERM = ["Read only", "Ask before writing", "Writes too"]
private let WEB_PERM = ["View only", "Ask before typing", "Types on its own"]

struct NodeSheet: View {
    @ObservedObject var st: AgentState
    let id: String

    init(st: AgentState, id: String) {
        self.st = st
        self.id = id
    }

    var body: some View {
        let n = st.node(id)
        let used = st.hot.contains(id)
        let labels: [String]? = {
            switch n.kind {
            case .app: return APP_PERM
            case .web: return WEB_PERM
            default: return nil
            }
        }()
        let base = !n.on ? "Not connected" : (used ? "In use right now" : "Connected")
        let state = base + (n.on && labels != nil && labels!.indices.contains(n.perm) ? " · \(labels![n.perm])" : "")
        NodeHead(n: n, used: used, state: state)
        AgText(n.desc, size: 14.5, color: Ag.softText, lh: 1.55)
        if n.on, let labels {
            VStack(alignment: .leading, spacing: 8) {
                AgText("What Sid can do", size: 12.5, weight: 650, color: Ag.muted, lh: 1.3)
                Seg3(labels: labels, selected: n.perm) { st.setNode(id, on: true, perm: $0) }
            }
        }
        if !n.last.isEmpty {
            VStack(alignment: .leading, spacing: 8) {
                AgText("Recently did", size: 12.5, weight: 650, color: Ag.muted, lh: 1.3)
                VStack(alignment: .leading, spacing: 6) {
                    ForEach(Array(n.last.enumerated()), id: \.offset) { _, line in
                        AgText(line, size: 13.5, lh: 1.45)
                            .padding(.horizontal, 12)
                            .padding(.vertical, 9)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .background(RoundedRectangle(cornerRadius: 12).fill(rgba(255, 255, 255, 0.05)))
                    }
                }
            }
        }
        NcBtns {
            if n.on {
                NcBtn(label: "Disconnect", onClick: { st.cutNode(id); st.sheet = nil }, kind: .danger, icon: "scissors")
            } else {
                NcBtn(label: "Connect", onClick: { st.connectNode(id); st.sheet = nil }, kind: .primary, icon: "link")
            }
            NcBtn(label: "Close", onClick: { st.sheet = nil })
        }
        HStack(spacing: 7) {
            AgIcon("lock", size: 14, tint: Ag.muted)
            AgText("Payments and passwords are never used, whichever permission you pick.", size: 12.5, color: Ag.muted, lh: 1.4)
        }
        .frame(maxWidth: .infinity)
    }
}

/// The top of a connection card: the star, its name and state, and what kind it is.
private struct NodeHead: View {
    let n: AgNode
    let used: Bool
    let state: String

    private var kindLabel: String {
        switch n.kind {
        case .app: return "App"
        case .skill: return "Skill"
        default: return "Web"
        }
    }

    var body: some View {
        HStack(spacing: 14) {
            star
            VStack(alignment: .leading, spacing: 0) {
                AgText(n.name, size: 19, weight: 700, lh: 1.3, ls: -0.02)
                AgText(state, size: 13, color: used ? Color(hex: 0x7BE0F6) : Ag.muted, lh: 1.4)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            AgText(kindLabel, size: 12, weight: 700, color: Ag.muted, lh: 1.1)
                .padding(.horizontal, 10)
                .frame(height: 24)
                .background(RoundedRectangle(cornerRadius: 12).fill(Ag.wash))
        }
    }

    private var star: some View {
        let fill: Color = used ? mix(Ag.brand, Ag.wash, 0.34) : (n.on ? Ag.wash : Color.clear)
        let ring: Color = used ? Ag.glow : (n.on ? Ag.line : rgba(143, 173, 255, 0.3))
        return AgIcon(n.icon, size: 25, tint: used ? Color.white : (n.on ? Ag.accent : Ag.muted))
            .frame(width: 54, height: 54)
            .background {
                Circle().fill(fill).agShadow(used ? rgba(83, 210, 240, 0.6) : Color.clear, blur: 20)
            }
            .overlay(Circle().strokeBorder(ring, lineWidth: used ? 2 : (n.on ? 1 : 1.4)))
    }
}

// MARK: - memory

private func usedText(_ n: Int) -> String { "used \(n) \(n == 1 ? "time" : "times")" }

private let MEM_USES: [String: [String]] = [
    "id": ["Join One Plate Club"],
    "spice": ["Pick tonight's dinner"],
    "quick": ["Pick tonight's dinner"],
    "brief": ["Dawn News summary"],
    "area": ["Find nearby places"],
]

struct MemorySheet: View {
    @ObservedObject var st: AgentState

    init(st: AgentState) { self.st = st }

    var body: some View {
        ShTitle(
            title: "Sid's memory", small: "\(st.mems.filter { $0.on }.count)/\(st.mems.count)",
            sub: "These are what missions use. Turning one off or making Sid forget it takes effect right away."
        )
        VStack(alignment: .leading, spacing: 8) {
            if st.mems.isEmpty {
                AgText("No memories", size: 14, color: Ag.muted, lh: 1.4).padding(8)
            }
            ForEach(Array(st.mems.enumerated()), id: \.element.id) { i, m in row(i, m) }
        }
        SwitchRow(title: "Don't remember this time", note: "When on, I won't save what I learn in this home", on: st.amnesia) { on in
            st.amnesia = on
            st.toast(on ? "I won't remember this time" : "I remember again", sub: on ? "I won't use memories or save anything new" : "")
        }
    }

    private func row(_ i: Int, _ m: AgMem) -> some View {
        HStack(spacing: 8) {
            VStack(alignment: .leading, spacing: 1) {
                AgText(m.text, size: 15, weight: 700, lh: 1.35, ls: -0.01)
                if !m.detail.isEmpty { AgText(m.detail, size: 13, color: Ag.softText, lh: 1.4) }
                AgText("\(m.source) · \(usedText(m.uses))", size: 12, color: Ag.muted, lh: 1.4)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .opacity(m.on ? 1 : 0.5)
            .agTap(scale: 1) { st.sheet = .memEdit(m.id) }
            AgSwitch(on: m.on) { st.mems[i].on = $0 }
            AgIcon("trash", size: 19, tint: Ag.muted)
                .frame(width: 40, height: 40)
                .agTap(scale: 0.9) { forget(i, m) }
        }
        .padding(.leading, 14)
        .padding(.trailing, 8)
        .padding(.vertical, 12)
        .frame(maxWidth: .infinity)
        .background(RoundedRectangle(cornerRadius: 18).fill(Ag.wash))
    }

    private func forget(_ i: Int, _ m: AgMem) {
        st.mems.remove(at: i)
        st.toast("Forgot it", sub: m.text, label: "Undo") { [weak st] in
            guard let st else { return }
            st.mems.insert(m, at: min(i, st.mems.count))
        }
    }
}

struct MemEditSheet: View {
    @ObservedObject var st: AgentState
    let id: String
    @State private var title: String
    @State private var detail: String

    init(st: AgentState, id: String) {
        self.st = st
        self.id = id
        let m = st.mems.first { $0.id == id }
        _title = State(initialValue: m?.text ?? "")
        _detail = State(initialValue: m?.detail ?? "")
    }

    var body: some View {
        if let i = st.mems.firstIndex(where: { $0.id == id }) {
            let m = st.mems[i]
            ShTitle(title: "Edit a memory", sub: "\(m.source) · \(usedText(m.uses))")
            MemField(label: "What Sid remembers", value: $title)
            if !m.detail.isEmpty { MemField(label: "Details", value: $detail) }
            VStack(alignment: .leading, spacing: 8) {
                AgText("Where this is used", size: 12.5, weight: 650, color: Ag.muted, lh: 1.3)
                AgFlow(hSpacing: 8, vSpacing: 8) {
                    ForEach(MEM_USES[id] ?? ["Not used anywhere yet"], id: \.self) { PlainChip(text: $0) }
                }
            }
            NcBtns {
                NcBtn(label: "Save", onClick: { save(i, m) }, kind: .primary)
                NcBtn(label: "Forget", onClick: { forget(i, m) }, kind: .danger, icon: "trash")
                NcBtn(label: "Back to the list", onClick: { st.sheet = .memory })
            }
        } else {
            Color.clear.frame(height: 0).onAppear { st.sheet = .memory }
        }
    }

    private func save(_ i: Int, _ m: AgMem) {
        let text = title.trimmingCharacters(in: .whitespacesAndNewlines)
        if !text.isEmpty {
            var edited = m
            edited.text = text
            edited.detail = detail.trimmingCharacters(in: .whitespacesAndNewlines)
            st.mems[i] = edited
        }
        st.toast("Updated", sub: text)
        st.sheet = .memory
    }

    private func forget(_ i: Int, _ m: AgMem) {
        st.mems.remove(at: i)
        st.toast("Forgot it", sub: m.text, label: "Undo") { [weak st] in
            guard let st else { return }
            st.mems.insert(m, at: min(i, st.mems.count))
        }
        st.sheet = .memory
    }
}

/// `.me-f`: a label over a rounded text field.
private struct MemField: View {
    let label: String
    @Binding var value: String
    @FocusState private var focused: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            AgText(label, size: 12.5, weight: 650, color: Ag.muted, lh: 1.3)
            TextField("", text: $value)
                .font(agFont(16, 400))
                .foregroundStyle(Ag.ink)
                .tint(Ag.accent)
                .focused($focused)
                .submitLabel(.done)
                .onSubmit { focused = false }
                .padding(.horizontal, 16)
                .frame(maxWidth: .infinity)
                .frame(height: 50)
                .background(RoundedRectangle(cornerRadius: 15).fill(Ag.pill))
        }
    }
}
