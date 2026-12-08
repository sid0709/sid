import SwiftUI
import UIKit

/*
 * The agent home: three places (Today · Sid · Missions) under one sky, a dock that morphs, sheets, a map of what Sid
 * is connected to, and a lock screen preview. On a wide screen the three places sit side by side.
 * Everything inside is in one named space, "agentHome": the drag of a to-do and the orb's frame are in it.
 */

struct AgentHome: View {
    @ObservedObject var st: AgentState
    let onExit: () -> Void
    var backText = "New tab"

    /// How much of the bottom the keyboard covers.
    @State private var imeBottom: CGFloat = 0
    /// How far the pager is dragged right now (the sky follows it).
    @State private var drag: CGFloat = 0

    var body: some View {
        GeometryReader { geo in
            // the safe area is read here; the layers below ignore it and place themselves by these numbers
            let insets = geo.safeAreaInsets
            let screenW = geo.size.width + insets.leading + insets.trailing
            let screenH = geo.size.height + insets.top + insets.bottom
            layers(top: insets.top, navBottom: insets.bottom, screenW: screenW, screenH: screenH)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .ignoresSafeArea()
        }
        .ignoresSafeArea(.keyboard)
        .environment(\.colorScheme, .dark)
        .preferredColorScheme(.dark)
    }

    private func layers(top: CGFloat, navBottom: CGFloat, screenW: CGFloat, screenH: CGFloat) -> some View {
        let wide = screenW >= 760
        let short = screenH < 760
        let dockSpace = 76 + navBottom
        let lift = max(navBottom, imeBottom)
        let sideW = screenW / 3.35
        let stageW = screenW * 1.35 / 3.35
        return ZStack(alignment: .topLeading) {
            Ag.bg
            SkyShift(pos: wide ? 0 : CGFloat(st.pane) - drag / max(1, screenW)).allowsHitTesting(false)
            VStack(spacing: 0) {
                TopBar(st: st, backText: backText, onBack: onExit, top: top, backMax: screenW * 0.44)
                if wide {
                    wideRow(short: short, dockSpace: dockSpace, sideW: sideW, stageW: stageW)
                } else {
                    AgPager(st: st, width: screenW, drag: $drag) { pane($0, wide: false, short: short, dockSpace: dockSpace) }
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                }
            }
            AgentDock(st: st, wide: wide)
                .frame(width: wide ? stageW - 28 : nil)
                .padding(.leading, wide ? sideW + 14 : 10)
                .padding(.trailing, wide ? 0 : 10)
                .padding(.bottom, lift + 6)
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottomLeading)
            Group {
                xray(top: top, navBottom: navBottom)
                scrim
                SheetHost(st: st, wide: wide, navBottom: navBottom).allowsHitTesting(st.sheet != nil)
                leashPop(top: top)
            }
            FlyChip(st: st)
            ToastHost(st: st, bottom: lift + 6 + 68 + 10)
            lockScreen(top: top, navBottom: navBottom)
        }
        .coordinateSpace(name: "agentHome")
        .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardWillChangeFrameNotification)) { note in
            guard let end = (note.userInfo?[UIResponder.keyboardFrameEndUserInfoKey] as? NSValue)?.cgRectValue else { return }
            let seconds = (note.userInfo?[UIResponder.keyboardAnimationDurationUserInfoKey] as? Double) ?? 0.25
            withAnimation(.easeInOut(duration: seconds)) { imeBottom = max(0, screenH - end.minY) }
        }
    }

    @ViewBuilder private func pane(_ i: Int, wide: Bool, short: Bool, dockSpace: CGFloat) -> some View {
        switch i {
        case 0: TodayPane(st: st, short: short, dockSpace: dockSpace)
        case 1: StagePane(st: st, wide: wide, short: short, dockSpace: dockSpace)
        default: MissionsPane(st: st, short: short, wide: wide, dockSpace: dockSpace)
        }
    }

    /// The three places side by side, 1 : 1.35 : 1, with a hair line on both sides of the middle one.
    private func wideRow(short: Bool, dockSpace: CGFloat, sideW: CGFloat, stageW: CGFloat) -> some View {
        HStack(spacing: 0) {
            pane(0, wide: true, short: short, dockSpace: dockSpace)
                .frame(width: sideW)
                .environment(\.agPaneWidth, sideW)
            pane(1, wide: true, short: short, dockSpace: dockSpace)
                .frame(width: stageW)
                .environment(\.agPaneWidth, stageW)
                .background(LinearGradient(colors: [rgba(255, 255, 255, 0.02), rgba(255, 255, 255, 0)], startPoint: .top, endPoint: .bottom))
                .overlay(alignment: .leading) { Rectangle().fill(Ag.line).frame(width: 1).offset(x: -0.5).allowsHitTesting(false) }
                .overlay(alignment: .trailing) { Rectangle().fill(Ag.line).frame(width: 1).offset(x: 0.5).allowsHitTesting(false) }
            pane(2, wide: true, short: short, dockSpace: dockSpace)
                .frame(width: sideW)
                .environment(\.agPaneWidth, sideW)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    // MARK: the layers over the places

    private func xray(top: CGFloat, navBottom: CGFloat) -> some View {
        ZStack {
            if st.xray {
                XrayOverlay(st: st, top: top, bottom: navBottom)
                    .transition(.asymmetric(insertion: .opacity.combined(with: .scale(scale: 1.03)), removal: .opacity))
            }
        }
        .animation(st.xray ? .agEase(0.4) : AgMotion.tween(200), value: st.xray)
    }

    private var scrim: some View {
        let on = st.sheet != nil || st.leashPop
        return Rectangle()
            .fill(rgba(2, 6, 16, 0.6))
            .opacity(on ? 1 : 0)
            .animation(AgMotion.tween(300), value: on)
            .onTapGesture { st.sheet = nil; st.leashPop = false }
            .allowsHitTesting(on)
    }

    private func leashPop(top: CGFloat) -> some View {
        let origin = UnitPoint(x: 0.92, y: 0)
        return ZStack(alignment: .topTrailing) {
            if st.leashPop {
                LeashPop(st: st)
                    .frame(maxWidth: .infinity)
                    .frame(maxWidth: 336)
                    .padding(.trailing, 12)
                    .padding(.top, top + 58)
                    .transition(.asymmetric(
                        insertion: .opacity.combined(with: .scale(scale: 0.92, anchor: origin)),
                        removal: .opacity.combined(with: .scale(scale: 0.96, anchor: origin))
                    ))
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topTrailing)
        .animation(st.leashPop ? .agSpring(0.32) : AgMotion.tween(180), value: st.leashPop)
    }

    private func lockScreen(top: CGFloat, navBottom: CGFloat) -> some View {
        ZStack {
            if st.lock {
                LockScreen(st: st, top: top, bottom: navBottom, onOpen: {
                    st.lock = false
                    st.focusMission(st.attention.first?.id ?? "")
                })
                .transition(.asymmetric(insertion: .opacity.combined(with: .scale(scale: 1.04)), removal: .opacity))
            }
        }
        .animation(st.lock ? .agEase(0.45) : AgMotion.tween(250), value: st.lock)
    }
}

/// The sky follows the pager: [pos] is the place (0...2) the pager is at, so it can be tweened with the pager.
private struct SkyShift: View, Animatable {
    var pos: CGFloat

    var animatableData: CGFloat {
        get { pos }
        set { pos = newValue }
    }

    var body: some View { AgSky(shift: -pos * 22) }
}

// MARK: - the pager

/// `HorizontalPager` over the three places. The places sit side by side and follow a sideways drag (9pt slop, nothing is
/// taken while a child holds the drag, rubber band at both ends); it settles on the next place after 20% of the width or a fling.
private struct AgPager<Content: View>: View {
    @ObservedObject var st: AgentState
    let width: CGFloat
    @Binding var drag: CGFloat
    @ViewBuilder let page: (Int) -> Content

    private enum Mode { case idle, horizontal, ignored }
    @State private var mode = Mode.idle
    @State private var lastX: CGFloat = 0
    @State private var lastT: TimeInterval = 0
    @State private var velocity: CGFloat = 0
    @GestureState private var live = false

    private let slop: CGFloat = 9

    var body: some View {
        HStack(spacing: 0) {
            ForEach(0..<3, id: \.self) { i in
                page(i).frame(width: width).environment(\.agPaneWidth, width)
            }
        }
        .frame(width: width * 3, alignment: .leading)
        .offset(x: -CGFloat(st.pane) * width + drag)
        .frame(width: width, alignment: .leading)
        .clipped()
        .simultaneousGesture(
            DragGesture(minimumDistance: slop)
                .updating($live) { _, state, _ in state = true }
                .onChanged { follow($0) }
                .onEnded { settle($0) }
        )
        .onChange(of: live) { if !live && mode != .idle { cancel() } }
    }

    /// The drag without the slop (the pager starts to move from where the slop was crossed).
    private func past(_ dx: CGFloat) -> CGFloat { dx > 0 ? max(0, dx - slop) : min(0, dx + slop) }

    private func follow(_ v: DragGesture.Value) {
        let dx = v.translation.width
        let t = v.time.timeIntervalSinceReferenceDate
        if mode == .idle {
            // decided once per drag: sideways, and not a drag one of the children has taken
            mode = (!st.pagerLocked && abs(dx) > abs(v.translation.height)) ? .horizontal : .ignored
            lastX = dx
            lastT = t
            velocity = 0
        }
        if mode == .horizontal && st.pagerLocked {
            // a child took hold of the drag after the pager had started (a thumb on a slider): let go
            mode = .ignored
            withAnimation(.agEase(0.3)) { drag = 0 }
        }
        guard mode == .horizontal else { return }
        if t > lastT { velocity = velocity * 0.4 + (dx - lastX) / CGFloat(t - lastT) * 0.6 }
        lastX = dx
        lastT = t
        drag = resisted(past(dx))
    }

    /// The drag [e] of the current place as the pager's offset: free inside the three places, a rubber band past the ends.
    private func resisted(_ e: CGFloat) -> CGFloat {
        let base = -CGFloat(st.pane) * width
        let raw = base + e
        let target: CGFloat
        if raw > 0 {
            target = band(raw)
        } else if raw < -2 * width {
            target = -2 * width + band(raw + 2 * width)
        } else {
            target = raw
        }
        return target - base
    }

    private func band(_ x: CGFloat) -> CGFloat {
        let d = max(1, width)
        return (x < 0 ? -1 : 1) * (1 - 1 / (abs(x) * 0.55 / d + 1)) * d
    }

    private func settle(_ v: DragGesture.Value) {
        defer { mode = .idle }
        guard mode == .horizontal else { return }
        let e = past(v.translation.width)
        // a pause before the finger lifts is not a fling
        let speed = v.time.timeIntervalSinceReferenceDate - lastT > 0.1 ? 0 : velocity
        var target = st.pane
        if abs(speed) > 450 {
            target += speed < 0 ? 1 : -1
        } else if abs(e) > width * 0.2 {
            target += e < 0 ? 1 : -1
        }
        target = min(2, max(0, target))
        withAnimation(.agEase(0.5)) {
            st.pane = target
            drag = 0
        }
    }

    private func cancel() {
        mode = .idle
        withAnimation(.agEase(0.5)) { drag = 0 }
    }
}

// MARK: - the top bar

private struct TopBar: View {
    @ObservedObject var st: AgentState
    let backText: String
    let onBack: () -> Void
    let top: CGFloat
    let backMax: CGFloat

    var body: some View {
        HStack(spacing: 8) {
            AgCapWidth(max: backMax) {
                HStack(spacing: 6) {
                    AgIcon("back", size: 18, tint: Ag.ink)
                    SidMark(width: 10, tint: Ag.brand)
                        .frame(width: 18, height: 18)
                        .background(RoundedRectangle(cornerRadius: 6).fill(Ag.wash))
                    AgText(backText, size: 13.5, weight: 650, lh: 1.2, maxLines: 1)
                }
                .padding(.leading, 8)
                .padding(.trailing, 14)
            }
            .frame(height: 40)
            .background(Capsule().fill(Ag.pill))
            .agTap(onBack)
            .layoutPriority(1)
            ModeLabel(st: st)
            HStack(spacing: 6) {
                AgIcon("shield", size: 17, tint: Ag.accent)
                AgText(LEASH[st.leash].0, size: 13.5, weight: 720, color: Ag.accent, lh: 1.2, maxLines: 1)
            }
            .padding(.leading, 10)
            .padding(.trailing, 14)
            .frame(height: 40)
            .background(Capsule().fill(Ag.pill))
            .agTap { st.leashPop.toggle() }
            .layoutPriority(1)
        }
        .padding(.leading, 12)
        .padding(.trailing, 12)
        .padding(.top, top + 10)
        .padding(.bottom, 6)
    }
}

/// The "Agent" label: a tap opens the three modes. (A long press goes back to the index of screens of the demo.)
private struct ModeLabel: View {
    @ObservedObject var st: AgentState
    @Environment(\.agOpenIndex) private var openIndex

    var body: some View {
        HStack(spacing: 8) {
            glow
            AgText(st.amnesia ? "Agent · not remembering" : "Agent", size: 14, weight: 740, lh: 1.2, ls: 0.01, maxLines: 1)
        }
        .frame(maxWidth: .infinity)
        .frame(height: 40)
        .contentShape(Rectangle())
        .gesture(
            LongPressGesture(minimumDuration: 0.6).onEnded { _ in openIndex?() }
                .exclusively(before: TapGesture().onEnded { st.sheet = .modes })
        )
        .accessibilityAddTraits(.isButton)
    }

    @ViewBuilder private var glow: some View {
        if st.amnesia {
            ZStack {
                Circle().fill(rgba(147, 162, 194, 0.2)).frame(width: 15, height: 15)
                Circle().fill(Ag.muted).frame(width: 9, height: 9)
            }
            .frame(width: 9, height: 9)
        } else {
            TimelineView(.animation) { tl in
                let p = 1 - 0.55 * AgLoop.reverse(tl.date.timeIntervalSinceReferenceDate, 1.2)
                ZStack {
                    Circle().fill(RadialGradient(colors: [rgba(83, 210, 240, 0.9 * p), rgba(83, 210, 240, 0)], center: .center, startRadius: 0, endRadius: 14))
                        .frame(width: 28, height: 28)
                    Circle().fill(rgba(83, 210, 240, 0.2)).frame(width: 15, height: 15)
                    Circle().fill(Ag.glow).frame(width: 9, height: 9)
                }
                .frame(width: 9, height: 9)
            }
        }
    }
}

// MARK: - how much to hand over

private struct LeashPop: View {
    @ObservedObject var st: AgentState

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 24)
        VStack(alignment: .leading, spacing: 12) {
            AgText("How much should Sid do on its own?", size: 16, weight: 700, lh: 1.3, ls: -0.01)
            Seg3(labels: LEASH.map { $0.0 }, selected: st.leash, icons: LEASH.map { $0.1 }, onSelect: { st.leash = $0 })
            AgText(LEASH[st.leash].2, size: 13, color: Ag.softText, lh: 1.5)
                .frame(minHeight: 20, alignment: .topLeading)
            HStack(alignment: .top, spacing: 9) {
                AgIcon("lock", size: 16, tint: Color(hex: 0xFFA99C)).padding(.top, 2)
                Lead("Things that can't be undone", " like submitting, paying or deleting are always asked first, whichever you pick. Payments and passwords are never used.",
                     size: 12.5, color: Ag.muted, lh: 1.5)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
            .padding(.horizontal, 12)
            .padding(.vertical, 10)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(RoundedRectangle(cornerRadius: 14).fill(rgba(255, 139, 123, 0.08)))
            .overlay(RoundedRectangle(cornerRadius: 14).strokeBorder(rgba(255, 139, 123, 0.2), lineWidth: 1))
            HStack(spacing: 12) {
                VStack(alignment: .leading, spacing: 0) {
                    AgText("Don't remember this time", size: 14.5, weight: 700, lh: 1.4)
                    AgText("I won't use or save memories", size: 12.5, color: Ag.muted, lh: 1.4)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                AgSwitch(on: st.amnesia) { st.amnesia = $0 }
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 12)
            .frame(maxWidth: .infinity)
            .background(RoundedRectangle(cornerRadius: 18).fill(Ag.wash))
            AgText("See the gesture guide", size: 13, weight: 700, color: Ag.accent, lh: 1.2, align: .center)
                .padding(.vertical, 4)
                .padding(.horizontal, 2)
                .agTap(scale: 0.96) { st.leashPop = false; st.sheet = .help }
                .frame(maxWidth: .infinity)
        }
        .padding(14)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(shape.fill(Ag.sheet))
        .clipShape(shape)
        .overlay(shape.strokeBorder(Ag.line, lineWidth: 1))
        .modifier(AgElev(24, Color.black.opacity(0.6), corner: 24))
    }
}

// MARK: - the flying to-do, the toast

private struct FlyChip: View {
    @ObservedObject var st: AgentState

    var body: some View {
        if let title = st.dragTitle {
            let shape = RoundedRectangle(cornerRadius: 24)
            AgCapWidth(max: 240) {
                HStack(spacing: 8) {
                    AgIcon("grip", size: 18, tint: Color.white.opacity(0.8))
                    AgText(title, size: 14, color: .white, lh: 1.2, maxLines: 1)
                }
                .padding(.leading, 10)
                .padding(.trailing, 16)
            }
            .frame(height: 48)
            .background(shape.fill(LinearGradient(colors: [Color(hex: 0x3B63DB), Color(hex: 0x5584FB)], startPoint: .topLeading, endPoint: .bottomTrailing)))
            .overlay(shape.strokeBorder(Color.white.opacity(0.35), lineWidth: 1.5))
            .modifier(AgElev(18, rgba(20, 40, 140, 0.6), corner: 24))
            .scaleEffect(1.04)
            // the finger is 40pt in from the left and 26pt down from the top of the chip
            .offset(x: st.dragAt.x - 40, y: st.dragAt.y - 26)
            .allowsHitTesting(false)
        }
    }
}

private struct ToastHost: View {
    @ObservedObject var st: AgentState
    let bottom: CGFloat
    @State private var visible = false

    var body: some View {
        ZStack(alignment: .bottom) {
            if visible {
                card
                    .padding(.horizontal, 14)
                    .padding(.bottom, bottom)
                    .transition(.opacity.combined(with: .offset(y: 14)))
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottom)
        .animation(visible ? .agEase(0.32) : AgMotion.tween(200), value: visible)
        .task(id: st.toastGen) { @MainActor in
            if st.toastGen == 0 { return }
            visible = true
            try? await Task.sleep(nanoseconds: st.toastLabel != nil ? 5_200_000_000 : 3_200_000_000)
            if !Task.isCancelled { visible = false }
        }
    }

    private var card: some View {
        let ink = Color(hex: 0x101521)
        return HStack(spacing: 12) {
            VStack(alignment: .leading, spacing: 0) {
                AgText(st.toastMsg, size: 14, color: ink, lh: 1.35)
                if !st.toastSub.isEmpty { AgText(st.toastSub, size: 12.5, color: ink.opacity(0.75), lh: 1.35) }
            }
            if let label = st.toastLabel {
                AgText(label, size: 14, weight: 750, color: Color(hex: 0x2750D6), lh: 1.2, maxLines: 1)
                    .padding(.horizontal, 4)
                    .padding(.vertical, 6)
                    .agTap(scale: 0.95) { st.toastFn?(); visible = false }
            }
        }
        .padding(.leading, 16)
        .padding(.trailing, 14)
        .padding(.vertical, 12)
        .background(RoundedRectangle(cornerRadius: 16).fill(Color(hex: 0xE9EDF5)))
        .modifier(AgElev(16, Color.black.opacity(0.3), corner: 16))
    }
}
