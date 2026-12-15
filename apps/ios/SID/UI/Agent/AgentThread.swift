import SwiftUI

// The cards of the Sid pane's thread (AgentThread.kt). Each one is the `.th-s` card of the prototype or a small variation.

/// The width Compose gives a text: its single-line width, or the whole width it is offered once it has to wrap. (A
/// SwiftUI text that wraps only takes the width of its longest line.) It matters where the text sits beside something,
/// or inside something that hugs it.
struct AgWrapFull: Layout {
    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        guard let s = subviews.first else { return .zero }
        guard let w = proposal.width, w.isFinite else { return s.sizeThatFits(proposal) }
        let width = min(s.sizeThatFits(.unspecified).width, w)
        return CGSize(width: width, height: s.sizeThatFits(ProposedViewSize(width: width, height: nil)).height)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        subviews.first?.place(at: bounds.origin, anchor: .topLeading, proposal: ProposedViewSize(width: bounds.width, height: nil))
    }
}

extension View {
    func agWrapFull() -> some View { AgWrapFull { self } }
}

/// The `.th-s` card: a faint sheen over the card colour, a 1pt line, 14 inside, 10 between the parts.
struct ThCard<Content: View>: View {
    var line: Color = Ag.line
    var lineWidth: CGFloat = 1
    let content: Content

    init(line: Color = Ag.line, lineWidth: CGFloat = 1, @ViewBuilder content: () -> Content) {
        self.line = line
        self.lineWidth = lineWidth
        self.content = content()
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 10) { content }
            .padding(14)
            .frame(maxWidth: .infinity, alignment: .leading)
            .agCard(radius: 22, line: line, lineWidth: lineWidth)
    }
}

private struct ThHead: View {
    let text: String
    var icon: String? = nil

    init(_ text: String, icon: String? = nil) {
        self.text = text
        self.icon = icon
    }

    var body: some View {
        HStack(spacing: 8) {
            if let icon { AgIcon(icon, size: 16, tint: Ag.accent) } else { SidMark(width: 13) }
            AgText(text, size: 12.5, weight: 660, color: Ag.muted, lh: 1.2)
        }
    }
}

/// The pill chip (`.ag-chip`): 40 high, a one-tap answer or shortcut.
struct AgChip: View {
    let text: String
    var primary = false
    var icon: String? = nil
    let action: () -> Void

    init(_ text: String, primary: Bool = false, icon: String? = nil, action: @escaping () -> Void) {
        self.text = text
        self.primary = primary
        self.icon = icon
        self.action = action
    }

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 20)
        HStack(spacing: 6) {
            if let icon { AgIcon(icon, size: 16, tint: Ag.ink) }
            AgText(text, size: 14, weight: 660, color: primary ? .white : Ag.ink, lh: 1.2)
        }
        .padding(.horizontal, 15)
        .frame(height: 40)
        // iOS 26: a chip of glass, the brand colour in the main one
        .agPane(shape, fill: primary ? mix(Ag.brand, Ag.wash, 0.30) : Ag.wash, tint: primary ? Ag.brand.opacity(0.75) : nil, interactive: true)
        .overlay(shape.strokeBorder(primary ? rgba(143, 173, 255, 0.5) : Ag.line, lineWidth: 1))
        .agTap(action)
    }
}

/// A part of a line that can be tapped (a link of the hello card). The tag travels in the address.
func agLink(_ label: String, tag: String, size: CGFloat = 12.5) -> AttributedString {
    var a = AttributedString(label)
    a.link = URL(string: "sidagent://tag/\(tag)")
    a.foregroundColor = Ag.accent
    a.font = agFont(size, 700)
    return a
}

/// Text with parts that can be tapped (the links of the hello card); `onTag` gets the tag of the part that was tapped.
struct LinkedText: View {
    let text: AttributedString
    let onTag: (String) -> Void
    var size: CGFloat = 12.5
    var color: Color = Ag.muted

    init(text: AttributedString, onTag: @escaping (String) -> Void, size: CGFloat = 12.5, color: Color = Ag.muted) {
        self.text = text
        self.onTag = onTag
        self.size = size
        self.color = color
    }

    var body: some View {
        AgRich(text, size: size, color: color, lh: 1.5)
            .tint(Ag.accent)
            .environment(\.openURL, OpenURLAction { url in
                onTag(url.lastPathComponent)
                return .handled
            })
    }
}

/// The big greeting: 19 bold, tight (letter-spacing -0.02em), in the ink colour unless a part has its own.
private struct BigHello: View {
    let text: AttributedString

    var body: some View {
        var styled = text
        styled.font = agFont(19, 700)
        styled.tracking = -0.02 * 19
        return AgRich(styled, size: 19, color: Ag.ink, lh: 1.4)
    }
}

struct HelloCard: View {
    let n: Int
    let chips: [String]
    let onChip: (Int) -> Void
    let onTag: (String) -> Void

    init(n: Int, chips: [String], onChip: @escaping (Int) -> Void, onTag: @escaping (String) -> Void) {
        self.n = n
        self.chips = chips
        self.onChip = onChip
        self.onTag = onTag
    }

    /// The number of things is in a lighter blue.
    private var greeting: AttributedString {
        var all = AttributedString("Good afternoon, \(AgData.person).\n")
        var things = AttributedString("\(n) things")
        things.foregroundColor = Color(hex: 0x9DB8FF)
        all += things
        all += AttributedString(" you can hand to Sid today.")
        return all
    }

    private var guide: AttributedString {
        var t = AttributedString("Sid always sees this mode's tabs and remembers only what you allow. You can also speak or long-press to hand things over. ")
        t += agLink("Mode guide", tag: "mode")
        t += AttributedString(" · ")
        t += agLink("Gesture guide", tag: "help")
        return t
    }

    var body: some View {
        ThCard {
            ThHead("Sid")
            BigHello(text: greeting)
            AgFlow(hSpacing: 8, vSpacing: 8) {
                ForEach(Array(chips.enumerated()), id: \.offset) { i, c in AgChip(c) { onChip(i) } }
            }
            HStack(alignment: .top, spacing: 8) {
                AgIcon("eye", size: 15, tint: Ag.muted).padding(.top, 1)
                LinkedText(text: guide, onTag: onTag)
            }
        }
    }
}

/// Puts its one child at the trailing edge, at most `fraction` of the width (`BoxWithConstraints` + `widthIn`).
private struct BubbleEnd: Layout {
    let fraction: CGFloat

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        guard let s = subviews.first else { return .zero }
        let inner = s.sizeThatFits(ProposedViewSize(width: proposal.width.map { $0 * fraction }, height: nil))
        return CGSize(width: proposal.width ?? inner.width, height: inner.height)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        guard let s = subviews.first else { return }
        let inner = s.sizeThatFits(ProposedViewSize(width: bounds.width * fraction, height: nil))
        s.place(at: CGPoint(x: bounds.maxX - inner.width, y: bounds.minY), anchor: .topLeading, proposal: ProposedViewSize(inner))
    }
}

struct UserBubble: View {
    let text: String

    init(text: String) {
        self.text = text
    }

    var body: some View {
        let shape = UnevenRoundedRectangle(topLeadingRadius: 18, bottomLeadingRadius: 18, bottomTrailingRadius: 6, topTrailingRadius: 18)
        BubbleEnd(fraction: 0.84) {
            AgText(text, size: 14.5, lh: 1.45)
                .agWrapFull()
                .padding(.horizontal, 14)
                .padding(.vertical, 9)
                .agPane(shape, fill: rgba(85, 132, 251, 0.24), tint: Ag.brand.opacity(0.55))
                .overlay(shape.strokeBorder(rgba(143, 173, 255, 0.28), lineWidth: 1))
        }
    }
}

struct NoteCard: View {
    let text: String
    let chips: [String]
    let onChip: (Int) -> Void

    init(text: String, chips: [String], onChip: @escaping (Int) -> Void) {
        self.text = text
        self.chips = chips
        self.onChip = onChip
    }

    var body: some View {
        ThCard {
            ThHead("Sid")
            AgText(text, size: 14.5, lh: 1.55)
            if !chips.isEmpty {
                AgFlow(hSpacing: 8, vSpacing: 8) {
                    ForEach(Array(chips.enumerated()), id: \.offset) { i, c in AgChip(c, primary: i == 0) { onChip(i) } }
                }
            }
        }
    }
}

/// One question of a few ("How many people?") with its answers as chips and a line on what Sid used.
struct AskCard: View {
    let ask: AgAsk
    let onPick: (String) -> Void

    init(ask: AgAsk, onPick: @escaping (String) -> Void) {
        self.ask = ask
        self.onPick = onPick
    }

    var body: some View {
        ThCard {
            HStack(spacing: 8) {
                SidMark(width: 13)
                AgText("Just \(ask.total) quick questions first", size: 12.5, weight: 660, color: Ag.muted, lh: 1.2)
                    .frame(maxWidth: .infinity, alignment: .leading)
                HStack(spacing: 5) {
                    ForEach(0..<ask.total, id: \.self) { i in
                        RoundedRectangle(cornerRadius: 2).fill(i <= ask.idx ? Ag.brand : Ag.line).frame(width: 18, height: 4)
                    }
                }
            }
            AgText(ask.q, size: 18, weight: 740, lh: 1.45, ls: -0.015)
            AgFlow(hSpacing: 8, vSpacing: 8) {
                ForEach(Array(ask.opts.enumerated()), id: \.offset) { _, o in AgChip(o) { onPick(o) } }
            }
            HStack(alignment: .top, spacing: 8) {
                AgIcon("net", size: 15, tint: Ag.muted).padding(.top, 1)
                AgText(ask.hint, size: 12.5, color: Ag.muted, lh: 1.5)
            }
        }
    }
}

/// The mission in the thread: its status, its route and its result, never its controls (those are in the missions pane).
struct LiveCard: View {
    let m: AgMission
    let onGo: () -> Void

    init(m: AgMission, onGo: @escaping () -> Void) {
        self.m = m
        self.onGo = onGo
    }

    var body: some View {
        let line: Color = m.state == .needs ? rgba(255, 176, 32, 0.6) : (m.state == .done ? rgba(47, 191, 126, 0.5) : Ag.line)
        let thick = m.state == .needs || m.state == .done
        let (txt, bg, fg) = stateChip(m.state, stepWait: m.stepWait)
        let counted = m.state == .running || m.state == .paused
        ThCard(line: line, lineWidth: thick ? 1.5 : 1) {
            HStack(spacing: 8) {
                StatusChip(txt + (counted ? " \(m.done)/\(m.stepCount)" : ""), bg: bg, fg: fg, dot: m.state == .running)
                AgText(m.title, size: 13, weight: 700, lh: 1.2, maxLines: 1)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
            RouteStrip(phases: m.phases, step: { m.step($0) }, state: m.state)
            status
        }
    }

    @ViewBuilder private var status: some View {
        switch m.state {
        case .running:
            HStack(spacing: 9) {
                Spinner()
                AgText(m.current.isEmpty ? "Getting ready" : m.current, size: 14, weight: 650, lh: 1.3)
            }
        case .needs, .blocked, .error:
            AgChip(m.state == .needs ? "Go and confirm" : "See what happened", primary: true, icon: "hand", action: onGo)
        case .paused:
            AgText(m.note.isEmpty ? "Paused" : m.note, size: 14, weight: 650, lh: 1.3)
        case .done:
            if let res = m.res { ResultView(res: res, bg: Ag.wash) }
        default:
            EmptyView()
        }
    }
}

/// "Remember this?": what Sid learned, asked before it is kept.
struct MemQCard: View {
    let text: String
    let src: String
    let onYes: () -> Void
    let onNo: () -> Void

    init(text: String, src: String, onYes: @escaping () -> Void, onNo: @escaping () -> Void) {
        self.text = text
        self.src = src
        self.onYes = onYes
        self.onNo = onNo
    }

    var body: some View {
        ThCard {
            ThHead("Remember this?", icon: "net")
            AgText(text, size: 16.5, weight: 720, lh: 1.4, ls: -0.01)
            AgText(src, size: 12.5, color: Ag.muted, lh: 1.4)
            HStack(spacing: 8) {
                AgChip("Remember", primary: true, action: onYes)
                AgChip("Just this time", action: onNo)
            }
            HStack(alignment: .top, spacing: 8) {
                AgIcon("lock", size: 15, tint: Ag.muted).padding(.top, 1)
                AgText("Memories stay on your phone. You can edit or forget them anytime in the memory list.", size: 12.5, color: Ag.muted, lh: 1.5)
            }
        }
    }
}

/// A source line: a coloured letter and the name of the page.
private struct SourceRow: View {
    let name: String
    let hue: Double
    let letter: String

    var body: some View {
        HStack(spacing: 10) {
            AgText(letter, size: 10, weight: 750, color: .white, lh: 1)
                .frame(width: 18, height: 18)
                .background(RoundedRectangle(cornerRadius: 6).fill(hsl(hue, 0.52, 0.40)))
            AgText(name, size: 13.5, weight: 620, lh: 1.2, maxLines: 1)
        }
        .padding(.horizontal, 10)
        .frame(maxWidth: .infinity, alignment: .leading)
        .frame(height: 46)
        .background(RoundedRectangle(cornerRadius: 14).fill(Ag.wash))
    }
}

struct AnswerCard: View {
    let text: String
    let sources: [String]
    let mode: String
    let onSource: (String) -> Void

    init(text: String, sources: [String], mode: String, onSource: @escaping (String) -> Void) {
        self.text = text
        self.sources = sources
        self.mode = mode
        self.onSource = onSource
    }

    var body: some View {
        ThCard {
            ThHead("Sid")
            AgText(text, size: 14.5, lh: 1.55)
            AgText(mode == "agent" ? "Written by Sid's agent. It can be wrong." : mode == "live" ? "Written by Claude. It can be wrong." : "This is a sample answer.", size: 12, color: Ag.muted, lh: 1.4)
            ForEach(Array(sources.enumerated()), id: \.offset) { _, s in
                SourceRow(name: s, hue: 148, letter: String(s.prefix(1))).agTap { onSource(s) }
            }
        }
    }
}

/// What a finished mission hands back: key facts, a checklist, or a short summary with its source.
struct ResultView: View {
    let res: AgRes
    var bg: Color = rgba(255, 255, 255, 0.05)

    init(res: AgRes, bg: Color = rgba(255, 255, 255, 0.05)) {
        self.res = res
        self.bg = bg
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) { content }
            .padding(.horizontal, 14)
            .padding(.vertical, 12)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(RoundedRectangle(cornerRadius: 16).fill(bg))
    }

    @ViewBuilder private var content: some View {
        switch res {
        case .rows(let title, let rows):
            AgText(title, size: 14, weight: 700, lh: 1.4)
            VStack(alignment: .leading, spacing: 6) {
                ForEach(Array(rows.enumerated()), id: \.offset) { _, kv in
                    HStack(alignment: .top, spacing: 10) {
                        AgText(kv.0, size: 13.5, color: Ag.muted).frame(width: 84, alignment: .leading)
                        AgText(kv.1, size: 13.5, weight: 600).frame(maxWidth: .infinity, alignment: .leading)
                    }
                }
            }
            .padding(.horizontal, 12)
            .padding(.vertical, 10)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(RoundedRectangle(cornerRadius: 14).fill(rgba(255, 255, 255, 0.05)))
        case .items(let title, let items):
            AgText(title, size: 14, weight: 700, lh: 1.4)
            ForEach(Array(items.enumerated()), id: \.offset) { _, it in ThCheckRow(text: it) }
        case .summary(let lines, let source):
            ForEach(Array(lines.enumerated()), id: \.offset) { i, l in
                HStack(alignment: .top, spacing: 8) {
                    AgText("•", size: 15.5, lh: 1.65)
                    HStack(alignment: .top, spacing: 4) {
                        AgText(l, size: 15.5, lh: 1.65).agWrapFull()
                        AgText("\(i + 1)", size: 11, weight: 760, color: Ag.accent, lh: 1)
                            .frame(width: 19, height: 19)
                            .background(RoundedRectangle(cornerRadius: 7).fill(rgba(85, 132, 251, 0.18)))
                            .padding(.top, 4)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
            }
            SourceRow(name: source, hue: 8, letter: "D")
        }
    }
}

/// A tick-off line of a checklist result.
private struct ThCheckRow: View {
    let text: String
    @State private var on = false

    var body: some View {
        HStack(spacing: 12) {
            ZStack {
                RoundedRectangle(cornerRadius: 5).fill(on ? Ag.brand : Color.clear)
                RoundedRectangle(cornerRadius: 5).strokeBorder(on ? Ag.brand : Color(hex: 0x7F8BA3), lineWidth: 1.5)
                if on { AgIcon("check", size: 15, tint: .white, stroke: 2.6) }
            }
            .frame(width: 22, height: 22)
            AgText(text, size: 15, color: on ? Ag.muted : Ag.ink, lh: 1.3, strike: on)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .frame(height: 40)
        .agTap(scale: 1) { on.toggle() }
    }
}
