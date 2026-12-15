import SwiftUI

// The Missions pane: what waits for the person first, then what is running, what is scheduled, and the record.

struct MissionsPane: View {
    @ObservedObject var st: AgentState
    let short: Bool
    let wide: Bool
    let dockSpace: CGFloat
    @State private var query = ""

    var body: some View {
        let needs = st.attention
        let run = st.running
        let fin = Array(st.finished.reversed())
        let total = fin.count + st.hist.count
        let q = query.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        ScrollViewReader { proxy in
            ScrollView(showsIndicators: false) {
                VStack(alignment: .leading, spacing: 14) {
                    title(needs: needs.count, run: run.count).agAppear()
                    MsSection(title: "Your turn", count: needs.count, delay: 0.06) {
                        if needs.isEmpty { EmptyRow("check", title: "Nothing is waiting for you", sub: "Anything that needs a check shows up here first") }
                        ForEach(needs) { m in
                            if m.state == .needs && !m.card.isEmpty {
                                LiveChoiceCard(st: st, m: m)
                            } else if m.state == .needs && !m.options.isEmpty {
                                ChooseCard(st: st, m: m, wide: wide)
                            } else if m.state == .needs {
                                DecisionCard(st: st, m: m)
                            } else {
                                BlockedCard(st: st, m: m)
                            }
                        }
                    }
                    MsSection(title: "In progress", count: run.count, delay: 0.12) {
                        if run.isEmpty { EmptyRow("route", title: "No missions in progress", sub: "Drag something from Today, or tell Sid") }
                        ForEach(run) { RunCard(st: st, m: $0) }
                    }
                    MsSection(title: "Scheduled & watching", count: st.sched.count, delay: 0.18) {
                        if st.sched.isEmpty { EmptyRow("clock", title: "Nothing scheduled", sub: "Pick “Daily” or “When it changes” on a mission pass and it gathers here") }
                        ForEach(st.sched) { SchedCard(st: st, s: $0) }
                    }
                    // scrolled to 8pt under the title, so the id sits 8pt above the section (and the layout is put back)
                    .padding(.top, 8).id("sched").padding(.top, -8)
                    MsSection(title: "Finished", count: total, delay: 0.24) {
                        if total >= 3 { SearchField(value: $query) }
                        ForEach(fin.filter { q.isEmpty || ($0.title + " " + resText($0.res)).lowercased().contains(q) }) { DoneCard(st: st, m: $0) }
                        ForEach(st.hist.filter { q.isEmpty || ($0.title + " " + $0.res).lowercased().contains(q) }) { HistCard(st: st, h: $0) }
                    }
                    .padding(.top, 8).id("fin").padding(.top, -8)
                }
                .frame(maxWidth: .infinity)
                .padding(.horizontal, 14)
                .padding(.top, 4)
                .padding(.bottom, dockSpace + 20)
            }
            .scrollDismissesKeyboard(.interactively)
            // `animateScrollTo(y - 8dp)` once the part is there, then forget it
            .task(id: st.msScroll) { @MainActor in
                guard let key = st.msScroll else { return }
                try? await Task.sleep(nanoseconds: 80_000_000)
                if Task.isCancelled { return }
                withAnimation(.agEase(0.5)) { proxy.scrollTo(key, anchor: .top) }
                st.msScroll = nil
            }
        }
    }

    private func title(needs: Int, run: Int) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 0) {
            AgText("Missions", size: short ? 26 : 30, weight: 790, lh: 1.2, ls: -0.035)
            Spacer(minLength: 0)
            AgText(needs > 0 ? "\(needs) need you" : (run > 0 ? "\(run) in progress" : "All quiet"), size: 13, color: Ag.muted, lh: 1.4)
        }
        .padding(.horizontal, 4)
        .padding(.top, 2)
    }
}

private struct MsSection<Content: View>: View {
    let title: String
    let count: Int
    /// How late the section comes in when the pane opens (the sections follow one another).
    var delay: Double = 0
    @ViewBuilder let content: () -> Content

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            SectionTitle(title, count: count)
            content()
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .agAppear(delay: delay)
    }
}

/// `.ms-q`: the search field of the record.
private struct SearchField: View {
    @Binding var value: String

    var body: some View {
        HStack(spacing: 8) {
            AgIcon("search", size: 18, tint: Ag.muted)
            ZStack(alignment: .leading) {
                if value.isEmpty { AgText("Search the record", size: 15, color: Ag.muted, lh: 1.2).allowsHitTesting(false) }
                TextField("", text: $value)
                    .font(agFont(15, 400))
                    .foregroundStyle(Ag.ink)
                    .tint(Ag.accent)
                    .textInputAutocapitalization(.never)
                    .submitLabel(.done)
            }
        }
        .padding(.horizontal, 14)
        .frame(maxWidth: .infinity)
        .frame(height: 42)
        .agPane(Capsule(), fill: Ag.pill)
    }
}
