import SwiftUI

// The Today pane: the day as a river with a "now" line, a digest of what happened while the person was away.

private let NOW_MIN = 15 * 60 + 12

private func minutesOf(_ t: String) -> Int {
    guard let r = t.range(of: "[0-9]+:[0-9]+", options: .regularExpression) else { return 0 }
    let parts = t[r].split(separator: ":")
    let v = (Int(parts[0]) ?? 0) * 60 + (Int(parts[1]) ?? 0)
    return t.hasPrefix("Tomorrow") ? v + 1440 : v
}

/// "Tuesday, Dec 8" (the Kotlin formats with `EEEE, MMM d` in English).
private let TODAY_FORMAT: DateFormatter = {
    let f = DateFormatter()
    f.locale = Locale(identifier: "en_US_POSIX")
    f.dateFormat = "EEEE, MMM d"
    return f
}()

private let LINK_BLUE = Color(hex: 0x9DB8FF)

struct TodayPane: View {
    @ObservedObject var st: AgentState
    let short: Bool
    let dockSpace: CGFloat

    var body: some View {
        ScrollView(showsIndicators: false) {
            VStack(alignment: .leading, spacing: 14) {
                HStack(alignment: .firstTextBaseline, spacing: 0) {
                    AgText("Today", size: short ? 26 : 30, weight: 790, lh: 1.2, ls: -0.035)
                    Spacer(minLength: 0)
                    AgText(TODAY_FORMAT.string(from: Date()), size: 13, color: Ag.muted, lh: 1.4)
                }
                .padding(.horizontal, 4)
                .padding(.top, 2)
                .agAppear()
                Digest(st: st).agAppear(delay: 0.06)
                hint.agAppear(delay: 0.12)
                River(st: st)
            }
            .frame(maxWidth: .infinity)
            .padding(.horizontal, 14)
            .padding(.top, 4)
            .padding(.bottom, dockSpace + 20)
        }
        .scrollDismissesKeyboard(.interactively)
    }

    private var hint: some View {
        var text = AttributedString("Hold the handle and drag it to the ")
        text += agBoldRun("Sid orb", 12, LINK_BLUE)
        text += AttributedString(" below to hand it over.")
        return HStack(spacing: 6) {
            AgIcon("grip", size: 14, tint: Ag.muted)
            AgRich(text, size: 12, color: Ag.muted, lh: 1.4)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, 4)
        .offset(y: -4)
    }
}

// MARK: - the digest

private struct Digest: View {
    @ObservedObject var st: AgentState

    private var line: AttributedString {
        let nd = st.attention.count
        let dn = st.finished.count
        var out = AttributedString()
        if nd > 0 {
            out += agBoldRun("\(nd) to confirm", 14, LINK_BLUE)
            out += AttributedString(" waiting for you.")
        } else if dn > 0 {
            out += AttributedString("Just finished ")
            out += agBoldRun("\(dn)", 14, LINK_BLUE)
            out += AttributedString(".")
        } else {
            out += AttributedString("I sent the morning brief and sorted ")
            out += agBoldRun("12", 14, LINK_BLUE)
            out += AttributedString(" receipt emails.")
        }
        return out
    }

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 22)
        HStack(spacing: 12) {
            AgIcon("route", size: 19, tint: Color(hex: 0xB4C8FF))
                .frame(width: 38, height: 38)
                .background(RoundedRectangle(cornerRadius: 13).fill(rgba(85, 132, 251, 0.28)))
            VStack(alignment: .leading, spacing: 0) {
                AgText("While you were away", size: 12, color: Ag.muted, lh: 1.45)
                AgRich(line, size: 14, color: Ag.ink, lh: 1.45)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            AgIcon("chev", size: 16, tint: Ag.muted)
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 12)
        .frame(maxWidth: .infinity)
        .overlay(shape.strokeBorder(rgba(143, 173, 255, 0.24), lineWidth: 1))
        .clipShape(shape)
        .agGradientPane(shape, LinearGradient(colors: [rgba(85, 132, 251, 0.2), rgba(83, 210, 240, 0.08)], startPoint: .topLeading, endPoint: .bottomTrailing),
                        tint: Ag.brand.opacity(0.32), interactive: true)
        .agTap(scale: 0.98) { st.goPane(2) }
    }
}

// MARK: - the river

private struct River: View {
    @ObservedObject var st: AgentState

    /// The to-dos in order with the "now" line put in front of the first one that is still to come.
    private func rows() -> [(id: String, item: AgTodayItem?)] {
        var out: [(id: String, item: AgTodayItem?)] = st.today.map { ($0.id, $0) }
        let at = st.today.firstIndex { minutesOf($0.time) > NOW_MIN } ?? st.today.count
        out.insert(("now", nil), at: at)
        return out
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            ForEach(Array(rows().enumerated()), id: \.element.id) { n, row in
                Group {
                    if let item = row.item { TodayRow(st: st, item: item) } else { NowRow() }
                }
                .agAppear(delay: 0.18 + Double(min(n, 6)) * 0.06)
            }
        }
        .frame(maxWidth: .infinity)
        .background(alignment: .topLeading) {
            LinearGradient(
                stops: [
                    .init(color: rgba(143, 173, 255, 0.05), location: 0),
                    .init(color: rgba(143, 173, 255, 0.3), location: 0.1),
                    .init(color: rgba(143, 173, 255, 0.3), location: 0.9),
                    .init(color: rgba(143, 173, 255, 0.05), location: 1),
                ],
                startPoint: .top, endPoint: .bottom
            )
            .frame(width: 2)
            .padding(.vertical, 6)
            .padding(.leading, 21)
        }
    }
}

private struct NowRow: View {
    var body: some View {
        HStack(spacing: 0) {
            AgText("Now \(NOW_MIN / 60):" + String(format: "%02d", NOW_MIN % 60), size: 11.5, weight: 800, color: Color(hex: 0x04202A), lh: 1.1, ls: 0.03, tnum: true)
                .padding(.horizontal, 10)
                .frame(height: 22)
                .agPane(Capsule(), fill: Ag.glow, tint: Ag.glow.opacity(0.85))
                .modifier(AgElev(12, rgba(83, 210, 240, 0.6), corner: 11))
            Spacer(minLength: 0)
        }
        .frame(height: 26)
        .background(alignment: .leading) {
            LinearGradient(colors: [Ag.glow, Ag.glow.opacity(0)], startPoint: .leading, endPoint: .trailing)
                .frame(height: 1.5)
                .padding(.leading, 14)
        }
    }
}

private struct TodayRow: View {
    let st: AgentState
    let item: AgTodayItem

    private var delegable: Bool { item.mission != nil && !item.bySid && !item.done }

    var body: some View {
        ZStack(alignment: .leading) {
            dot
            HStack(spacing: 10) {
                VStack(alignment: .leading, spacing: 0) {
                    AgText(item.title, size: 15, weight: 700, lh: 1.35, ls: -0.01)
                    AgText(item.sub, size: 12.5, color: Ag.muted, lh: 1.4).padding(.top, 1)
                    AgFlow(hSpacing: 5, vSpacing: 5) {
                        TgTag(item.time, kind: 3)
                        TgTag(item.src, kind: item.src == "Memory" ? 0 : 2)
                        if item.bySid { TgTag(item.done ? "Sid did it" : (item.running ? "Sid is on it" : "Sid does it on its own"), kind: 1) }
                    }
                    .padding(.top, 6)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                trailing
            }
            .padding(.leading, 14)
            .padding(.trailing, delegable ? 6 : 10)
            .padding(.vertical, 12)
            .frame(maxWidth: .infinity)
            .agCard(radius: 20)
            .opacity(item.done ? 0.6 : 1)
            .padding(.leading, 46)
        }
        .frame(maxWidth: .infinity)
    }

    /// The dot on the river.
    @ViewBuilder private var dot: some View {
        if item.bySid {
            Circle().fill(rgba(85, 132, 251, 0.3)).frame(width: 16, height: 16)
                .overlay(Circle().fill(Color(hex: 0x5584FB)).padding(3))
                .offset(x: 13)
        } else {
            Circle().fill(rgba(143, 173, 255, 0.35)).frame(width: 14, height: 14)
                .overlay(Circle().fill(Ag.paper).padding(2))
                .offset(x: 14)
        }
    }

    @ViewBuilder private var trailing: some View {
        if delegable {
            GoButton(label: "Hand over", quiet: false) { st.delegate(item) }
            Grip(st: st, item: item)
        } else if item.running && !item.done {
            GoButton(label: "See mission", quiet: true) { st.goPane(2) }
        } else if item.auto {
            AgSwitch(on: item.autoOn) { _ in st.toggleAuto(item.id) }
        } else if item.done {
            AgIcon("check", size: 16, tint: Ag.ok)
                .frame(width: 30, height: 30)
                .background(Circle().fill(rgba(47, 191, 126, 0.2)))
        }
    }
}

private struct GoButton: View {
    let label: String
    let quiet: Bool
    let onClick: () -> Void

    var body: some View {
        AgText(label, size: 13.5, weight: 720, color: quiet ? Ag.ink : .white, lh: 1.2)
            .fixedSize(horizontal: true, vertical: false)
            .padding(.horizontal, 14)
            .frame(height: 38)
            .agPane(Capsule(), fill: quiet ? rgba(255, 255, 255, 0.08) : mix(Ag.brand, Ag.wash, 0.30), tint: quiet ? nil : Ag.brand.opacity(0.8), interactive: true)
            .overlay { if !quiet { Capsule().strokeBorder(rgba(143, 173, 255, 0.4), lineWidth: 1) } }
            .agTap(onClick)
    }
}

/// The handle: hold it and drag the to-do onto Sid's orb in the dock. The flying chip is drawn by the home.
private struct Grip: View {
    let st: AgentState
    let item: AgTodayItem
    @State private var active = false
    @GestureState private var touching = false

    var body: some View {
        AgIcon("grip", size: 18, tint: active ? .white : Ag.muted)
            .frame(width: 30, height: 48)
            .contentShape(RoundedRectangle(cornerRadius: 12))
            .gesture(
                DragGesture(minimumDistance: 5, coordinateSpace: .named("agentHome"))
                    .updating($touching) { _, state, _ in state = true }
                    .onChanged { v in
                        if !active {
                            active = true
                            st.pagerLocked = true
                            st.dragTitle = item.title
                        }
                        st.dragAt = v.location
                    }
                    .onEnded { v in
                        st.dragAt = v.location
                        let hit = st.catching
                        finish()
                        if hit { st.delegate(item) } else { st.toast("Drop it on the Sid orb to hand it over", sub: "Or tap “Hand over”") }
                    }
            )
            // a drag that is cancelled by the system never reaches onEnded
            .onChange(of: touching) { if !touching && active { finish() } }
    }

    private func finish() {
        active = false
        st.dragTitle = nil
        st.pagerLocked = false
    }
}
