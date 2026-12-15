import SwiftUI

// The cards of the missions pane that wait for the person: a decision to approve, options to choose from, a block.

private struct PaneWidthKey: EnvironmentKey {
    static let defaultValue: CGFloat = 390
}

extension EnvironmentValues {
    /// How wide the pane that holds a card is (the home sets it for each pane). The option carousel sizes its cards from it,
    /// where the Kotlin asks its BoxWithConstraints.
    var agPaneWidth: CGFloat {
        get { self[PaneWidthKey.self] }
        set { self[PaneWidthKey.self] = newValue }
    }
}

/// `.dc` / `.rc`: the card surface. It flashes once when the person is sent here from the Sid pane.
struct MsCard<Content: View>: View {
    @ObservedObject var st: AgentState
    let id: String
    var ring: Color = Ag.line
    var ringWidth: CGFloat = 1
    var glow: Color? = nil
    var pad = true
    @ViewBuilder let content: () -> Content
    /// The cyan ring: it comes at once and fades over 1.3s.
    @State private var flash: Double = 0

    var body: some View {
        VStack(alignment: .leading, spacing: 10) { content() }
            .padding(.horizontal, pad ? 14 : 0)
            .padding(.vertical, 14)
            .frame(maxWidth: .infinity, alignment: .leading)
            .agCard(radius: 24, line: ring, lineWidth: ringWidth)
            .overlay(RoundedRectangle(cornerRadius: 24).strokeBorder(Ag.glow.opacity(flash), lineWidth: 2).allowsHitTesting(false))
            .modifier(AgElev(glow == nil ? 0 : 14, glow ?? .clear, corner: 24))
            .task(id: st.flashId == id) { @MainActor in
                guard st.flashId == id else { return }
                var now = Transaction()
                now.disablesAnimations = true
                withTransaction(now) { flash = 1 }
                try? await Task.sleep(nanoseconds: 150_000_000)
                if Task.isCancelled { return }
                withAnimation(AgMotion.tween(1300)) { flash = 0 }
                st.flashId = nil
            }
    }
}

struct MsHeader<Left: View, Right: View>: View {
    @ViewBuilder let left: () -> Left
    @ViewBuilder let right: () -> Right

    var body: some View {
        HStack(spacing: 8) {
            left().fixedSize()
            HStack(spacing: 0) {
                Spacer(minLength: 0)
                right()
            }
            .frame(maxWidth: .infinity)
        }
        .frame(maxWidth: .infinity)
    }
}

/// `.dc-site`: a lock and the site, or just text.
struct SiteText: View {
    let site: String
    var icon: String? = "lock"

    var body: some View {
        HStack(spacing: 5) {
            if let icon { AgIcon(icon, size: 13, tint: Ag.muted) }
            AgText(site, size: 12, color: Ag.muted, lh: 1.3, maxLines: 1)
        }
    }
}

/// The title and the line under it: they sit closer than the other rows of the card.
struct MsTitle: View {
    let title: String
    var sub: String? = nil

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            AgText(title, size: 17, weight: 700, lh: 1.35, ls: -0.015)
            if let sub, !sub.isEmpty { AgText(sub, size: 13.5, color: Ag.muted, lh: 1.5) }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

private struct KeyRows: View {
    let rows: [(String, String)]

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            ForEach(Array(rows.enumerated()), id: \.offset) { _, row in
                HStack(alignment: .top, spacing: 10) {
                    AgText(row.0, size: 13.5, color: Ag.muted).frame(width: 84, alignment: .leading)
                    AgText(row.1, size: 13.5, weight: 600).frame(maxWidth: .infinity, alignment: .leading)
                }
            }
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 10)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(RoundedRectangle(cornerRadius: 14).fill(rgba(255, 255, 255, 0.05)))
    }
}

private let NEEDS_BG = rgba(255, 176, 32, 0.20)
private let NEEDS_FG = Color(hex: 0xFFC766)

// MARK: - slide to approve

/// A live mission's question that offers answers: the card both of the phone's views draw, under the question, with Stop
/// while the run goes on and Never mind while it waits.
struct LiveChoiceCard: View {
    let st: AgentState
    let m: AgMission

    var body: some View {
        MsCard(st: st, id: m.id, ring: rgba(255, 176, 32, 0.65), ringWidth: 1.8, glow: rgba(255, 176, 32, 0.12)) {
            MsHeader {
                StatusChip("Needs you", bg: NEEDS_BG, fg: NEEDS_FG)
            } right: {
                SiteText(site: m.sites.first ?? m.title, icon: nil)
            }
            MsTitle(title: m.askText, sub: m.title)
            if let preview = m.preview { MissionPreview(image: preview) { st.exit?() } }
            ChoiceCardView(
                why: m.why, choices: m.card, look: CardLook(ink: Ag.ink, muted: Ag.muted, accent: Ag.accent, line: Ag.line),
                onAnswer: { st.liveAnswer(m, $0) })
            HStack(spacing: 0) {
                if m.runsOn {
                    AgBtn("Stop", kind: .danger) { st.stop(m) }
                } else {
                    AgBtn("Never mind", kind: .danger) { st.drop(m) }
                }
                Spacer(minLength: 0)
            }
        }
    }
}

struct DecisionCard: View {
    let st: AgentState
    let m: AgMission

    var body: some View {
        if let c = m.confirm {
            MsCard(st: st, id: m.id, ring: rgba(255, 176, 32, 0.65), ringWidth: 1.8, glow: rgba(255, 176, 32, 0.12)) {
                MsHeader {
                    StatusChip("Needs you", bg: NEEDS_BG, fg: NEEDS_FG)
                } right: {
                    if c.site.isEmpty { SiteText(site: m.title, icon: nil) } else { SiteText(site: c.site) }
                }
                MsTitle(title: c.title, sub: m.title + (c.body.isEmpty ? "" : " · " + c.body))
                RouteStrip(phases: m.phases, step: { m.step($0) }, state: m.state)
                KeyRows(rows: c.rows)
                if !c.notes.isEmpty {
                    VStack(alignment: .leading, spacing: 2) {
                        ForEach(Array(c.notes.enumerated()), id: \.offset) { _, n in
                            HStack(alignment: .top, spacing: 6) {
                                AgText("•", size: 13.5, lh: 1.5)
                                AgText(n, size: 13.5, lh: 1.5).frame(maxWidth: .infinity, alignment: .leading)
                            }
                        }
                    }
                }
                SlideConfirm(label: "Slide to \(c.primary.lowercased())", onDone: { st.approve(m) }, onDragging: { st.pagerLocked = $0 })
                AgFlow(hSpacing: 8, vSpacing: 8) {
                    ForEach(Array(c.others.enumerated()), id: \.offset) { _, other in
                        AgBtn(other.0, kind: other.1 ? .danger : .normal) {
                            if other.1 { st.drop(m) } else { st.toast("Opening the form so you can edit", sub: m.sites.first ?? "") }
                        }
                    }
                }
            }
        }
    }
}

// MARK: - choose one of the options

private let TAG_LABEL = ["Memory", "Just said", "Page"]

/// Keeps the home's pager still while a finger is on a horizontal list (the Kotlin's nested scroll does that for free).
private struct LockPager: ViewModifier {
    let st: AgentState
    @GestureState private var touching = false

    func body(content: Content) -> some View {
        content
            .simultaneousGesture(
                DragGesture(minimumDistance: 0)
                    .updating($touching) { _, state, _ in state = true }
                    .onChanged { _ in st.pagerLocked = true }
                    .onEnded { _ in st.pagerLocked = false }
            )
            .onChange(of: touching) { if !touching { st.pagerLocked = false } }
    }
}

struct ChooseCard: View {
    let st: AgentState
    let m: AgMission
    let wide: Bool
    @Environment(\.agPaneWidth) private var paneWidth

    var body: some View {
        // the card is the pane less its 14pt sides; the cards of the list sit inside 14pt more
        let inner = paneWidth - 28 - 28
        let optW = wide ? min(300, inner * 0.86) : inner * 0.78
        MsCard(st: st, id: m.id, ring: rgba(255, 176, 32, 0.65), ringWidth: 1.8, glow: rgba(255, 176, 32, 0.12), pad: false) {
            VStack(alignment: .leading, spacing: 10) {
                MsHeader {
                    StatusChip("Needs you", bg: NEEDS_BG, fg: NEEDS_FG)
                } right: {
                    SiteText(site: m.title, icon: nil)
                }
                MsTitle(title: "Which one should I go with?", sub: m.optBody)
                RouteStrip(phases: m.phases, step: { m.step($0) }, state: m.state)
            }
            .padding(.horizontal, 14)
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(alignment: .top, spacing: 10) {
                    ForEach(m.options) { o in
                        OptCard(o: o, w: optW) { st.pick(m, o) }
                    }
                }
                .scrollTargetLayout()
                .padding(.top, 2)
                .padding(.bottom, 8)
            }
            .contentMargins(.horizontal, 14, for: .scrollContent)
            .scrollTargetBehavior(.viewAligned)
            .modifier(LockPager(st: st))
            HStack(spacing: 0) {
                AgBtn("Never mind", kind: .danger) { st.drop(m) }
                Spacer(minLength: 0)
            }
            .padding(.horizontal, 14)
        }
    }
}

private struct OptCard: View {
    let o: AgOpt
    let w: CGFloat
    let onPick: () -> Void
    @State private var open = false

    private var fitColor: Color {
        switch o.fitLevel {
        case 0: return Color(hex: 0x7BDDAA)
        case 1: return Color(hex: 0xFFD38A)
        default: return Color(hex: 0xFFA99C)
        }
    }

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 22)
        VStack(alignment: .leading, spacing: 8) {
            picture
            AgText(o.label, size: 17, weight: 700, lh: 1.3, ls: -0.015)
                .padding(.horizontal, 2)
                .padding(.top, 2)
            AgFlow(hSpacing: 6, vSpacing: 6) {
                ForEach(o.meta, id: \.self) { tag in
                    AgText(tag, size: 11.5, weight: 650, color: Ag.softText, lh: 1.1)
                        .padding(.horizontal, 9)
                        .frame(height: 22)
                        .background(Capsule().fill(rgba(255, 255, 255, 0.07)))
                }
            }
            .padding(.horizontal, 2)
            AgText(o.fit, size: 13, weight: 700, color: fitColor, lh: 1.4).padding(.horizontal, 2)
            why
            AgBtn("I'll go with this", kind: o.primary ? .primary : .normal, height: 46, radius: 15, size: 15, bg: o.primary ? nil : rgba(255, 255, 255, 0.08), fill: true, action: onPick)
        }
        .padding(10)
        .frame(width: w, alignment: .leading)
        .clipShape(shape)
        .overlay(shape.strokeBorder(o.primary ? rgba(143, 173, 255, 0.75) : Ag.line, lineWidth: o.primary ? 1.8 : 1))
        // iOS 26: a pane of glass, with a breath of brand blue in the one Sid suggests
        .agPane(shape, fill: Ag.wash, tint: o.primary ? Ag.brand.opacity(0.3) : nil)
        .modifier(AgElev(o.primary ? 12 : 0, o.primary ? rgba(85, 132, 251, 0.24) : .clear, corner: 22))
    }

    private var picture: some View {
        ZStack(alignment: .topLeading) {
            AgImg(ih: o.ih)
            if !o.badge.isEmpty {
                AgText(o.badge, size: 11.5, weight: 760, color: .white, lh: 1.1)
                    .padding(.horizontal, 10)
                    .frame(height: 24)
                    .agPane(Capsule(), fill: rgba(6, 10, 20, 0.7), tint: Color.black.opacity(0.25))
                    .padding(8)
            }
        }
    }

    /// "Why this one?": it opens in place and the card grows (`animateContentSize`, a critically damped spring).
    private var why: some View {
        let link = Color(hex: 0x9DB8FF)
        return VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 6) {
                AgText("Why this one?", size: 12.5, weight: 700, color: link, lh: 1.2)
                AgIcon("chev-d", size: 14, tint: link).rotationEffect(.degrees(open ? 180 : 0))
            }
            .frame(height: 32)
            .agTap(scale: 1) { withAnimation(.spring(response: 0.314, dampingFraction: 1)) { open.toggle() } }
            if open {
                VStack(alignment: .leading, spacing: 7) {
                    ForEach(Array(o.why.enumerated()), id: \.offset) { _, reason in
                        HStack(alignment: .top, spacing: 8) {
                            TgTag(TAG_LABEL[reason.tag], kind: reason.tag)
                            AgText(reason.text, size: 12.5, color: reason.neg ? Color(hex: 0xFFB9AE) : Ag.softText, lh: 1.45)
                                .frame(maxWidth: .infinity, alignment: .leading)
                        }
                    }
                }
                .padding(.top, 2)
                .padding(.bottom, 4)
                .transition(.identity)
            }
        }
        .padding(.horizontal, 2)
        .frame(maxWidth: .infinity, alignment: .leading)
        .clipped()
    }
}

// MARK: - it cannot go on

private func errChip(_ k: AgErrKind) -> (String, String) {
    switch k {
    case .login: return ("lock", "Login needed")
    case .site: return ("warn", "Blocked")
    case .net: return ("wifi-off", "Connection lost")
    case .perm: return ("scissors", "Permission changed")
    }
}

struct BlockedCard: View {
    let st: AgentState
    let m: AgMission

    var body: some View {
        if let e = m.err {
            let (icon, label) = errChip(e.kind)
            MsCard(st: st, id: m.id, ring: rgba(255, 107, 94, 0.6), ringWidth: 1.8, glow: rgba(255, 107, 94, 0.10)) {
                MsHeader {
                    StatusChip(label, bg: rgba(255, 107, 94, 0.18), fg: Color(hex: 0xFF9D8F), icon: icon)
                } right: {
                    SiteText(site: e.kind == .perm && e.node != nil ? st.node(e.node!).name : (m.sites.first ?? ""), icon: nil)
                }
                MsTitle(title: e.title, sub: e.why)
                RouteStrip(phases: m.phases, step: { m.step($0) }, state: m.state)
                HStack(alignment: .top, spacing: 9) {
                    AgIcon("shield", size: 16, tint: Ag.ok).padding(.top, 1)
                    AgText(e.safe, size: 13, color: Color(hex: 0xBFEBD3), lh: 1.45).frame(maxWidth: .infinity, alignment: .leading)
                }
                .padding(.horizontal, 12)
                .padding(.vertical, 10)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(RoundedRectangle(cornerRadius: 14).fill(rgba(47, 191, 126, 0.10)))
                .overlay(RoundedRectangle(cornerRadius: 14).strokeBorder(rgba(47, 191, 126, 0.25), lineWidth: 1))
                AgFlow(hSpacing: 8, vSpacing: 8) {
                    switch e.kind {
                    case .perm: AgBtn(e.primary, kind: .primary, icon: "link") { st.reconnect(m) }
                    case .login: AgBtn(e.primary, kind: .primary, icon: "ext") { st.toast("Opening your tab", sub: "Sid never types passwords") }
                    default: AgBtn(e.primary, kind: .primary, icon: "reload") { st.retry(m) }
                    }
                    if st.hub == nil {
                        if e.kind == .site || e.kind == .net {
                            AgBtn("Do it in the tab myself") { st.toast("Opening your tab", sub: "You can finish this one yourself") }
                        }
                        AgBtn("Record") { st.sheet = .detail(m) }
                    }
                    AgBtn("Drop it", kind: .danger) { st.drop(m) }
                }
            }
        }
    }
}
