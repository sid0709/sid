import SwiftUI

// The Sid pane: the constellation, one line about what Sid is doing, and the thread of cards.
// The small helpers below are what the Kotlin gets from Compose (tween, Modifier.shadow with an elevation,
// SpanStyle); the panes, the dock and the home share them.

/// Compose's animation numbers (the looping ones are AgLoop in AgentOrb.swift).
enum AgMotion {
    /// `tween(ms)` with no easing named: Compose's FastOutSlowIn.
    static func tween(_ ms: Double) -> Animation { .timingCurve(0.4, 0, 0.2, 1, duration: ms / 1000) }
}

/// Compose's `Modifier.shadow(elevation, shape, clip = false, ambientColor, spotColor)` (and a CSS box-shadow) for a rounded
/// rectangle of [corner]: a soft shadow that falls a little and is only drawn outside the shape, so a glass surface does not
/// get darker inside and the content is not part of any compositing group.
struct AgElev: ViewModifier {
    let elevation: CGFloat
    let color: Color
    let corner: CGFloat

    private let bleed: CGFloat = 80

    init(_ elevation: CGFloat, _ color: Color, corner: CGFloat) {
        self.elevation = elevation
        self.color = color
        self.corner = corner
    }

    func body(content: Content) -> some View {
        content.background {
            if elevation > 0 {
                Canvas { ctx, size in
                    let shape = RoundedRectangle(cornerRadius: corner).path(in: CGRect(x: bleed, y: bleed, width: size.width - 2 * bleed, height: size.height - 2 * bleed))
                    var outside = Path()
                    outside.addRect(CGRect(origin: .zero, size: size))
                    outside.addPath(shape)
                    ctx.clip(to: outside, style: FillStyle(eoFill: true))
                    ctx.addFilter(.shadow(color: color, radius: elevation * 0.6, x: 0, y: elevation * 0.25, options: .shadowOnly))
                    ctx.fill(shape, with: .color(.black))
                }
                .padding(-bleed)
                .allowsHitTesting(false)
            }
        }
    }
}

/// `widthIn(max = ...)`: as wide as the content wants, up to [max] (a `frame(maxWidth:)` would grow to [max]).
struct AgCapWidth: Layout {
    let max: CGFloat

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        guard let s = subviews.first else { return .zero }
        return s.sizeThatFits(ProposedViewSize(width: Swift.min(proposal.width ?? max, max), height: proposal.height))
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        subviews.first?.place(at: bounds.origin, anchor: .topLeading, proposal: ProposedViewSize(width: bounds.width, height: bounds.height))
    }
}

/// `SpanStyle(color = ..., fontWeight = FontWeight.Bold)` over [text].
func agBoldRun(_ text: String, _ size: CGFloat, _ color: Color) -> AttributedString {
    var a = AttributedString(text)
    a.foregroundColor = color
    a.font = agFont(size, 700)
    return a
}

struct StagePane: View {
    @ObservedObject var st: AgentState
    let wide: Bool
    let short: Bool
    let dockSpace: CGFloat

    var body: some View {
        VStack(spacing: 0) {
            Hero(st: st, wide: wide, short: short)
            StatusLine(st: st)
            ThreadList(st: st, dockSpace: dockSpace)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}

// MARK: - the hero

/// The constellation with its fade as a value SwiftUI can tween (the Kotlin animates the float, the Constellation draws it).
private struct HeroMap: View, Animatable {
    @ObservedObject var st: AgentState
    var fade: CGFloat

    var animatableData: CGFloat {
        get { fade }
        set { fade = newValue }
    }

    var body: some View {
        Constellation(
            nodes: st.nodes, mems: st.mems, hot: st.hot, cut: Set(st.cut), orb: st.orb, fade: fade,
            onNode: { id in st.sheet = id == "mem" ? AgSheet.memory : AgSheet.node(id) },
            onCore: { st.xray = true }
        )
    }
}

private struct Hero: View {
    @ObservedObject var st: AgentState
    let wide: Bool
    let short: Bool

    var body: some View {
        let full: CGFloat = wide ? 290 : (short ? 196 : 236)
        let up: CGFloat = short ? 44 : 58
        let focus = st.focus
        ZStack(alignment: .top) {
            // the map is laid out at its full height and slid up in focus mode, the way the prototype moves `.cn`
            HeroMap(st: st, fade: focus ? 1 : 0)
                .animation(AgMotion.tween(350), value: focus)
                .frame(height: full)
                .offset(y: focus ? -up : 0)
            editChip(focus: focus)
        }
        .padding(.horizontal, 12)
        .frame(height: focus ? 92 : full, alignment: .top)
        .animation(.agEase(0.5), value: focus)
    }

    private func editChip(focus: Bool) -> some View {
        HStack(spacing: 5) {
            AgIcon("scissors", size: 14, tint: Ag.muted)
            AgText("Edit connections", size: 12, weight: 720, color: Ag.muted, lh: 1.2)
        }
        .padding(.leading, 10)
        .padding(.trailing, 12)
        .frame(height: 32)
        .agPane(Capsule(), fill: Ag.pill, interactive: true)
        .agTap { if !focus { st.xray = true } }
        .offset(y: -6)
        .opacity(focus ? 0 : 1)
        .animation(AgMotion.tween(350), value: focus)
        .allowsHitTesting(!focus)
    }
}

// MARK: - the line under the orb

private struct StatusLine: View {
    @ObservedObject var st: AgentState

    var body: some View {
        let needs = st.attention.first
        let run = st.missions.first { $0.state == .running }
        let paused = st.missions.first { $0.state == .paused }
        ZStack {
            if let needs {
                Stt(bold: "Waiting for your OK", rest: " · " + (needs.confirm?.title ?? needs.title), amber: true, icon: "hand", chev: true) { st.goPane(2) }
            } else if let run {
                Stt(bold: run.current.isEmpty ? "Getting ready" : run.current, rest: " · " + devLabel(run), spin: true)
            } else if let paused {
                Stt(bold: "Paused", rest: " · " + paused.title)
            } else if !st.webOn {
                Stt(bold: "Web is turned off", rest: " · I can't start new missions", amber: true, chev: true) { st.xray = true }
            } else {
                Stt(bold: "", rest: "Standing by · I'll start as soon as you call")
            }
        }
        .frame(maxWidth: .infinity, minHeight: 36)
        .padding(.horizontal, 14)
    }
}

/// `.stt`: one line of status with an optional spinner, icon and chevron; amber when it needs a tap from the person.
private struct Stt: View {
    let bold: String
    let rest: String
    var amber = false
    var spin = false
    var icon: String? = nil
    var chev = false
    var onClick: (() -> Void)? = nil

    private let warm = Color(hex: 0xFFD38A)

    private var label: AttributedString {
        var out = AttributedString()
        if !bold.isEmpty { out += agBoldRun(bold, 13.5, amber ? Color(hex: 0xFFE2AE) : Ag.ink) }
        out += AttributedString(rest)
        return out
    }

    private var row: some View {
        HStack(spacing: 8) {
            if spin { Spinner() }
            if let icon { AgIcon(icon, size: 16, tint: warm) }
            AgLines(size: 13.5, lh: 1.4, maxLines: 1, align: .center) {
                Text(label).font(agFont(13.5, 400)).foregroundStyle(amber ? warm : Ag.muted)
            }
            if chev { AgIcon("chev", size: 16, tint: warm) }
        }
    }

    var body: some View {
        if amber {
            let pill = row
                .padding(.leading, 10)
                .padding(.trailing, 12)
                .frame(minHeight: 32)
                .agPane(RoundedRectangle(cornerRadius: 16), fill: rgba(255, 176, 32, 0.14), tint: Ag.amber.opacity(0.32), interactive: onClick != nil)
                .overlay(RoundedRectangle(cornerRadius: 16).strokeBorder(rgba(255, 176, 32, 0.4), lineWidth: 1))
            if let onClick { pill.agTap(onClick) } else { pill }
        } else {
            row.padding(.horizontal, 4).frame(minHeight: 32)
        }
    }
}

// MARK: - the thread of cards

private struct ThreadList: View {
    @ObservedObject var st: AgentState
    let dockSpace: CGFloat

    var body: some View {
        ScrollViewReader { proxy in
            ScrollView(showsIndicators: false) {
                VStack(alignment: .leading, spacing: 12) {
                    ForEach(Array(st.thread.enumerated()), id: \.offset) { i, th in
                        // each card comes in with a spring, the first few one after the other
                        ThreadItem(st: st, i: i, th: th)
                            .agAppear(delay: i < 5 ? Double(i) * 0.07 : 0)
                    }
                }
                .frame(maxWidth: .infinity)
                .padding(.horizontal, 14)
                .padding(.top, 6)
                .padding(.bottom, dockSpace + 22)
            }
            // the list fades in over its first 16pt, like the DstIn gradient of the Kotlin
            .mask {
                VStack(spacing: 0) {
                    LinearGradient(colors: [.clear, .black], startPoint: .top, endPoint: .bottom).frame(height: 16)
                    Rectangle().fill(Color.black)
                }
            }
            .scrollDismissesKeyboard(.interactively)
            .onAppear { scrollToLast(proxy) }
            .onChange(of: st.thread.count) { scrollToLast(proxy) }
        }
    }

    /// `animateScrollToItem(lastIndex)`: the last card to the top of the list, as far as the content allows.
    private func scrollToLast(_ proxy: ScrollViewProxy) {
        guard let last = st.thread.indices.last else { return }
        DispatchQueue.main.async {
            withAnimation(.agEase(0.45)) { proxy.scrollTo(last, anchor: .top) }
        }
    }
}

private struct ThreadItem: View {
    let st: AgentState
    let i: Int
    let th: AgTh

    var body: some View {
        switch th {
        case .hello(let n, let chips):
            HelloCard(n: n, chips: chips, onChip: { st.helloChip($0) }, onTag: { tag in
                st.sheet = tag == "mode" ? AgSheet.modes : AgSheet.help
            })
        case .user(let text):
            UserBubble(text: text)
        case .note(let text, let chips):
            NoteCard(text: text, chips: chips, onChip: { st.noteChip(chips[$0]) })
        case .ask(let ask):
            AskCard(ask: ask, onPick: { st.answerAsk($0) })
        case .pass(let spec):
            PassCard(
                spec: spec,
                onChange: { if st.thread.indices.contains(i) { st.thread[i] = .pass($0) } },
                onSet: { st.sheet = .where_(threadIndex: i, mission: nil) },
                onCancel: { st.cancelPass(i) },
                onSlide: { st.startPass(i) },
                onDragging: { st.pagerLocked = $0 }
            )
        case .live(let m):
            LiveCard(m: m, onGo: { st.focusMission(m.id) })
        case .memQ(let text, let src):
            MemQCard(
                text: text, src: src,
                onYes: {
                    if st.thread.indices.contains(i) { st.thread.remove(at: i) }
                    st.toast("I'll remember that", sub: text)
                },
                onNo: { if st.thread.indices.contains(i) { st.thread.remove(at: i) } }
            )
        case .answer(let text, let sources, let mode):
            AnswerCard(text: text, sources: sources, mode: mode, onSource: { st.toast("Opening \($0)…") })
        }
    }
}
