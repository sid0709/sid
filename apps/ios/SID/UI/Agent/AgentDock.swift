import SwiftUI

/*
 * The dock: the place you are in is wide, the other two are small. In the Sid place the wide part is the composer.
 * The glass is a real blur under the translucent dock colour (the Android version has no backdrop blur and uses a more
 * opaque colour). On iOS 26 the dock is one pane of Liquid Glass and the place you are in is a lens of glass that slides
 * (AgDockLens); before that the place you are in has its flat wash.
 */

private struct OrbRectKey: PreferenceKey {
    static var defaultValue: CGRect = .zero
    static func reduce(value: inout CGRect, nextValue: () -> CGRect) { value = nextValue() }
}

struct AgentDock: View {
    @ObservedObject var st: AgentState
    let wide: Bool
    /// The orb moves while the dock opens and closes; its place is only handed on once it has stopped.
    @State private var orbReport: Task<Void, Never>? = nil

    var body: some View {
        let needs = !st.attention.isEmpty
        let rightCount = needs ? st.attention.count : st.missions.filter { $0.state == .running || $0.state == .paused }.count
        let throwing = st.dragTitle != nil
        let catching = st.catching
        GeometryReader { geo in
            // what is left inside the 6pt padding, and what the place you are in gets of it (the other two are 56 each)
            let total = geo.size.width - 12
            let activeW = total - 112 - 12
            ZStack(alignment: .topLeading) {
                // iOS 26: the lens of glass behind the place you are in (nothing before that)
                AgDockLens(pane: st.pane, wide: wide, activeW: activeW, total: total)
                HStack(spacing: 6) {
                    if !wide {
                        DockItem(w: st.pane == 0 ? activeW : 56, active: st.pane == 0, icon: "sun", label: "Today", badge: st.todayBadge, amber: false, ring: false) { st.goPane(0) }
                    }
                    DockCenter(st: st, w: wide ? total : (st.pane == 1 ? activeW : 56), active: wide || st.pane == 1, throwing: throwing, catching: catching)
                    if !wide {
                        DockItem(w: st.pane == 2 ? activeW : 56, active: st.pane == 2, icon: "route", label: "Missions", badge: rightCount, amber: needs, ring: needs && st.pane != 2) { st.goPane(2) }
                    }
                }
                .padding(6)
                .frame(width: geo.size.width, height: geo.size.height, alignment: .leading)
                .animation(.agEase(0.46), value: st.pane)
            }
        }
        .frame(height: 68)
        .modifier(AgDockSurface())
        .modifier(AgElev(20, Color.black.opacity(0.5), corner: 34))
        .onPreferenceChange(OrbRectKey.self) { rect in
            // the orb button reports itself in the home's space; a drag is judged against it
            guard rect != .zero, rect != st.orbRect else { return }
            orbReport?.cancel()
            orbReport = Task { @MainActor in
                try? await Task.sleep(nanoseconds: 80_000_000)
                if !Task.isCancelled { st.orbRect = rect }
            }
        }
    }
}

/// An item grows its label sideways, like `expandHorizontally` (pinned to the end while it opens).
private struct Expand: Layout {
    var progress: CGFloat

    var animatableData: CGFloat {
        get { progress }
        set { progress = newValue }
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        guard let s = subviews.first else { return .zero }
        let size = s.sizeThatFits(.unspecified)
        return CGSize(width: size.width * progress, height: size.height)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        subviews.first?.place(at: CGPoint(x: bounds.maxX, y: bounds.midY), anchor: .trailing, proposal: .unspecified)
    }
}

private struct DockItem: View {
    let w: CGFloat
    let active: Bool
    let icon: String
    let label: String
    let badge: Int
    let amber: Bool
    let ring: Bool
    let onClick: () -> Void

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 28)
        HStack(spacing: 0) {
            // the icon changes colour over 300 ms: two copies that cross-fade
            ZStack {
                AgIcon(icon, size: 22, tint: Ag.muted).opacity(active ? 0 : 1)
                AgIcon(icon, size: 22, tint: Ag.ink).opacity(active ? 1 : 0)
            }
            .animation(AgMotion.tween(300), value: active)
            Expand(progress: active ? 1 : 0) {
                HStack(spacing: 0) {
                    Color.clear.frame(width: 8, height: 1)
                    AgText(label, size: 14.5, weight: 740, color: active ? Ag.ink : Ag.muted, lh: 1.2, maxLines: 1)
                }
            }
            .clipped()
            .opacity(active ? 1 : 0)
            .animation(active ? AgMotion.tween(250) : AgMotion.tween(200), value: active)
        }
        .frame(width: w, height: 56)
        // on iOS 26 the lens of the dock is what marks the place you are in
        .background(shape.fill(active && !SidGlassSystem.isLiquid ? Ag.wash : Color.clear).animation(AgMotion.tween(300), value: active))
        .overlay { if ring { shape.strokeBorder(rgba(255, 176, 32, 0.55), lineWidth: 1.5) } }
        .overlay(alignment: .topTrailing) {
            if badge > 0 { DockBadge(n: badge, amber: amber).padding(.top, 5).padding(.trailing, 7) }
        }
        .clipShape(shape)
        .agTap(scale: 1, onClick)
    }
}

private struct DockBadge: View {
    let n: Int
    let amber: Bool

    private func chip(_ alpha: Double) -> some View {
        AgText("\(n)", size: 11, weight: 800, color: amber ? Color(hex: 0x241800) : .white, lh: 1, tnum: true)
            .padding(.horizontal, 5)
            .frame(minWidth: 18)
            .frame(height: 18)
            .background(Capsule().fill(amber ? Ag.amber : Ag.brand))
            .opacity(alpha)
    }

    var body: some View {
        if amber {
            TimelineView(.animation) { tl in
                chip(1 - 0.45 * AgLoop.reverse(tl.date.timeIntervalSinceReferenceDate, 0.75))
            }
        } else {
            chip(1)
        }
    }
}

private struct DockCenter: View {
    @ObservedObject var st: AgentState
    let w: CGFloat
    let active: Bool
    let throwing: Bool
    let catching: Bool
    @State private var text = ""
    @State private var listening = false

    private let fade = AnyTransition.asymmetric(
        insertion: AnyTransition.opacity.animation(AgMotion.tween(300).delay(0.16)),
        removal: AnyTransition.opacity.animation(AgMotion.tween(200))
    )

    private func send() {
        st.submit(text)
        text = ""
    }

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 28)
        let bg: Color = throwing ? mix(Ag.brand, Ag.wash, 0.26) : (active && !SidGlassSystem.isLiquid ? Ag.wash : Color.clear)
        let scale: CGFloat = catching ? 1.4 : (throwing ? 1.18 : 1)
        HStack(spacing: 0) {
            // the orb is the way back to the Sid place, and where a dragged to-do is dropped
            AgOrb(size: 34, state: listening ? .listen : st.orb)
                .scaleEffect(scale)
                .animation(.spring(response: 0.322, dampingFraction: 0.6), value: scale)
                .frame(width: 56, height: 56)
                .background(GeometryReader { g in Color.clear.preference(key: OrbRectKey.self, value: g.frame(in: .named("agentHome"))) })
                .agTap(scale: 1) { st.goPane(1) }
            if active {
                composer.transition(fade)
            }
        }
        .frame(width: w, height: 56, alignment: .leading)
        .background(shape.fill(bg).animation(AgMotion.tween(300), value: throwing ? 2 : (active ? 1 : 0)))
        .clipShape(shape)
        .overlay { ring(shape) }
        .modifier(AgElev(catching ? 18 : (throwing ? 14 : 0), catching ? rgba(83, 210, 240, 0.8) : (throwing ? rgba(85, 132, 251, 0.6) : Color.clear), corner: 28))
        .task(id: listening) { @MainActor in
            guard listening else { return }
            try? await Task.sleep(nanoseconds: 4_000_000_000)
            if !Task.isCancelled { listening = false }
        }
    }

    @ViewBuilder private func ring(_ shape: RoundedRectangle) -> some View {
        if catching {
            shape.strokeBorder(Color(hex: 0x53D2F0), lineWidth: 2.5)
        } else if throwing {
            shape.strokeBorder(rgba(143, 173, 255, 0.7), lineWidth: 2)
        }
    }

    /// The text field and, to its right, send (when there is text) or the microphone.
    private var composer: some View {
        HStack(spacing: 0) {
            ZStack(alignment: .leading) {
                if text.isEmpty { AgText("Talk to Sid…", size: 15.5, color: Ag.muted, lh: 1.2, maxLines: 1).allowsHitTesting(false) }
                TextField("", text: $text)
                    .font(agFont(15.5, 400))
                    .foregroundStyle(active ? Ag.ink : Ag.muted)
                    .tint(Ag.accent)
                    .submitLabel(.send)
                    .textInputAutocapitalization(.never)
                    .onSubmit { send() }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
            // iOS 26: both are beads of glass (the send one in the brand colour) that swap with a little pop
            if !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                AgIcon("send", size: 20, tint: .white)
                    .frame(width: 42, height: 42)
                    .agPane(Circle(), fill: Ag.brand, tint: Ag.brand.opacity(0.9), interactive: true)
                    .agTap(scale: 0.92) { send() }
                    .transition(.scale(scale: 0.6).combined(with: .opacity))
            } else {
                AgIcon("mic", size: 20, tint: listening ? .white : Ag.muted)
                    .frame(width: 42, height: 42)
                    .agPane(Circle(), fill: listening ? Color(hex: 0xE5484D) : Color.clear,
                            tint: listening ? Color(hex: 0xE5484D).opacity(0.85) : Color.white.opacity(0.06), interactive: true)
                    .agTap(scale: 0.92) { listening.toggle() }
                    .transition(.scale(scale: 0.6).combined(with: .opacity))
            }
        }
        .animation(.agSpring(0.3), value: text.isEmpty)
        .padding(.trailing, 6)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}
