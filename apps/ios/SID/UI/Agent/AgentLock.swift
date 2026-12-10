import SwiftUI

/*
 * The lock screen preview: what a notification from Sid looks like, and the one thing it will not let you do —
 * approve something that can't be undone without unlocking first.
 */

/// cubic-bezier(x1, y1, x2, y2) as an easing curve: the progress y for the time x (both 0...1).
private func bezierEase(_ x: Double, _ x1: Double, _ y1: Double, _ x2: Double, _ y2: Double) -> Double {
    func at(_ t: Double, _ a: Double, _ b: Double) -> Double { 3 * (1 - t) * (1 - t) * t * a + 3 * (1 - t) * t * t * b + t * t * t }
    var lo = 0.0
    var hi = 1.0
    for _ in 0..<24 {
        let mid = (lo + hi) / 2
        if at(mid, x1, x2) < x { lo = mid } else { hi = mid }
    }
    return at((lo + hi) / 2, y1, y2)
}

/// A dismissed notification fades (300 ms) while it slides 30pt to the left (350 ms).
private let noteLeave: AnyTransition = {
    func curve(_ seconds: Double) -> Animation { .timingCurve(0.4, 0, 0.2, 1, duration: seconds) }
    return .asymmetric(
        insertion: .identity,
        removal: AnyTransition.opacity.animation(curve(0.3)).combined(with: AnyTransition.offset(x: -30, y: 0).animation(curve(0.35)))
    )
}()

/// A value that goes 1 → .4 → 1 for ever (750 ms each way, ease in and out): the blink of a live dot.
private struct LockPulse<Content: View>: View {
    let content: (Double) -> Content

    init(@ViewBuilder content: @escaping (Double) -> Content) { self.content = content }

    var body: some View {
        TimelineView(.animation) { tl in
            let phase = tl.date.timeIntervalSinceReferenceDate.truncatingRemainder(dividingBy: 1.5) / 0.75
            let x = phase <= 1 ? phase : 2 - phase
            content(1 - 0.6 * bezierEase(x, 0.42, 0, 0.58, 1))
        }
    }
}

struct LockScreen: View {
    @ObservedObject var st: AgentState
    let top: CGFloat
    let bottom: CGFloat
    let onOpen: () -> Void

    @State private var auth = false
    @State private var gone = Set<Int>()

    private let attention = AgData.clubTitle

    init(st: AgentState, top: CGFloat, bottom: CGFloat, onOpen: @escaping () -> Void) {
        self.st = st
        self.top = top
        self.bottom = bottom
        self.onOpen = onOpen
    }

    var body: some View {
        ZStack {
            wallpaper
            VStack(spacing: 0) {
                island
                clock
                widget
                Spacer(minLength: 0)
                notes
                shortcuts
                homeBar
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            if auth { faceId }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .contentShape(Rectangle())
        .onTapGesture {}
        .task(id: auth) {
            guard auth else { return }
            do { try await Task.sleep(nanoseconds: 900_000_000) } catch { return }
            auth = false
            onOpen()
        }
    }

    // MARK: the wallpaper

    private var wallpaper: some View {
        Canvas { ctx, size in
            let all = Path(CGRect(origin: .zero, size: size))
            ctx.fill(all, with: .linearGradient(
                Gradient(stops: [
                    .init(color: Color(hex: 0x0B1330), location: 0), .init(color: Color(hex: 0x141B3D), location: 0.5),
                    .init(color: Color(hex: 0x0A1026), location: 1),
                ]),
                startPoint: .zero, endPoint: CGPoint(x: 0, y: size.height)
            ))
            ctx.fill(all, with: .radialGradient(
                Gradient(stops: [.init(color: Color(hex: 0x3C63E0), location: 0), .init(color: Color.clear, location: 0.62)]),
                center: CGPoint(x: size.width * 0.3, y: size.height * 0.08), startRadius: 0, endRadius: 520
            ))
            ctx.fill(all, with: .radialGradient(
                Gradient(stops: [.init(color: Color(hex: 0x2A9DB8), location: 0), .init(color: Color.clear, location: 0.6)]),
                center: CGPoint(x: size.width * 0.92, y: size.height * 0.72), startRadius: 0, endRadius: 480
            ))
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    // MARK: the top

    /// The black pill at the top that says something needs a check.
    private var island: some View {
        HStack(spacing: 10) {
            AgOrb(size: 28, state: .needs)
            VStack(alignment: .leading, spacing: 0) {
                AgText(attention, size: 12.5, weight: 700, color: .white, lh: 1.15, maxLines: 1)
                AgText("Needs a check before submitting", size: 10.5, color: Color(hex: 0xFFC766), lh: 1.15, maxLines: 1)
            }
            LockPulse { p in
                Circle().fill(Ag.amber).frame(width: 8, height: 8).agShadow(Ag.amber, blur: 12).opacity(p)
            }
        }
        .padding(.leading, 6)
        .padding(.trailing, 14)
        .frame(height: 40)
        .background(RoundedRectangle(cornerRadius: 20).fill(Color.black).agShadow(Color.black.opacity(0.4), blur: 24, y: 8))
        .padding(.top, top + 10)
    }

    private var clock: some View {
        VStack(spacing: 0) {
            AgText(dateText, size: 15, weight: 600, color: Color.white.opacity(0.85), lh: 1.3)
            AgText("15:12", size: 84, weight: 300, color: .white, lh: 1.05, ls: -0.04, tnum: true)
        }
        .padding(.top, 22)
    }

    private var dateText: String {
        let f = DateFormatter()
        f.locale = Locale(identifier: "en_US_POSIX")
        f.dateFormat = "EEEE, MMM d"
        return f.string(from: Date())
    }

    private var widget: some View {
        HStack(spacing: 12) {
            AgOrb(size: 30, state: st.orb)
            VStack(alignment: .leading, spacing: 0) {
                AgText("Today · 3 things to hand over", size: 14, weight: 700, color: .white, lh: 1.3)
                AgText("1 running · 1 to confirm · 2 scheduled", size: 12, color: Color.white.opacity(0.8), lh: 1.3)
            }
        }
        .padding(.leading, 12)
        .padding(.trailing, 18)
        .padding(.vertical, 10)
        .agPane(RoundedRectangle(cornerRadius: 22), fill: rgba(255, 255, 255, 0.14), tint: Color.white.opacity(0.12))
        .agAppear(delay: 0.08)
        .padding(.top, 14)
    }

    // MARK: the notifications

    private func dismiss(_ id: Int) {
        withAnimation(.timingCurve(0.4, 0, 0.2, 1, duration: 0.35)) { _ = gone.insert(id) }
    }

    private var notes: some View {
        VStack(spacing: 8) {
            if !gone.contains(1) {
                LockNote(amber: true, title: "Needs your OK", text: "\(attention) · please check before submitting", time: "now") {
                    HStack(spacing: 8) {
                        LockNoteBtn(label: "Open to check", primary: true) { auth = true }
                        LockNoteBtn(label: "Later", primary: false) { dismiss(1) }
                    }
                    .padding(.top, 10)
                    HStack(spacing: 6) {
                        AgIcon("lock", size: 13, tint: Color.white.opacity(0.75))
                        AgText("Approvals that can't be undone need you to unlock first", size: 11.5, color: Color.white.opacity(0.75), lh: 1.3)
                    }
                    .padding(.top, 8)
                }
                .agAppear(delay: 0.18)
                .transition(noteLeave)
            }
            if !gone.contains(2) {
                LockNote(amber: false, title: "Done", text: "Dawn News · summarized the private-mode article in 3 lines", time: "3 min ago") {}
                    .agAppear(delay: 0.26)
                    .transition(noteLeave)
            }
            if !gone.contains(3) {
                LockNote(amber: false, title: "Your turn to choose", text: "Compared 3 dinner options", time: "12 min ago") {}
                    .agAppear(delay: 0.34)
                    .transition(noteLeave)
            }
        }
        .frame(maxWidth: .infinity)
        .padding(.horizontal, 10)
        .padding(.bottom, 10)
    }

    private var shortcuts: some View {
        HStack(spacing: 0) {
            shortcut("sun")
            Spacer(minLength: 0)
            shortcut("globe")
        }
        .padding(.horizontal, 38)
        .padding(.top, 4)
        .padding(.bottom, 8)
        .agAppear(delay: 0.4)
    }

    private func shortcut(_ name: String) -> some View {
        AgIcon(name, size: 22, tint: .white)
            .frame(width: 48, height: 48)
            .agPane(Circle(), fill: rgba(255, 255, 255, 0.14), tint: Color.white.opacity(0.12))
    }

    private var homeBar: some View {
        RoundedRectangle(cornerRadius: 3)
            .fill(Color.white.opacity(0.85))
            .frame(height: 5)
            .frame(width: 140, height: 29)
            .agTap(scale: 1) { st.lock = false }
            .padding(.bottom, bottom + 12)
    }

    private var faceId: some View {
        VStack(spacing: 10) {
            LockPulse { p in
                RoundedRectangle(cornerRadius: 17).strokeBorder(Color.white, lineWidth: 2.5).frame(width: 56, height: 56).opacity(p)
            }
            AgText("Face ID", size: 14, weight: 700, color: .white, lh: 1.3, align: .center)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(rgba(5, 8, 20, 0.7))
    }
}

/// One notification: Sid's orb, a title and a line, the time, and whatever it can be answered with.
private struct LockNote<Actions: View>: View {
    let amber: Bool
    let title: String
    let text: String
    let time: String
    let actions: () -> Actions

    init(amber: Bool, title: String, text: String, time: String, @ViewBuilder actions: @escaping () -> Actions) {
        self.amber = amber
        self.title = title
        self.text = text
        self.time = time
        self.actions = actions
    }

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 22)
        VStack(alignment: .leading, spacing: 0) {
            HStack(alignment: .top, spacing: 10) {
                AgOrb(size: 30, state: amber ? .needs : .idle)
                VStack(alignment: .leading, spacing: 1) {
                    AgText(title, size: 14.5, weight: 700, color: .white, lh: 1.3)
                    AgText(text, size: 13, color: Color.white.opacity(0.82), lh: 1.35)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                AgText(time, size: 11.5, color: Color.white.opacity(0.7), lh: 1.3, maxLines: 1)
            }
            actions()
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .agPane(shape, fill: rgba(40, 48, 80, 0.78), tint: amber ? Ag.amber.opacity(0.22) : rgba(40, 48, 80, 0.5))
        .overlay(shape.strokeBorder(amber ? rgba(255, 176, 32, 0.6) : rgba(255, 255, 255, 0.12), lineWidth: amber ? 1.5 : 1))
    }
}

private struct LockNoteBtn: View {
    let label: String
    let primary: Bool
    let onClick: () -> Void

    var body: some View {
        AgText(label, size: 14, weight: 700, color: .white, lh: 1.2)
            .frame(maxWidth: .infinity)
            .frame(height: 40)
            .agPane(RoundedRectangle(cornerRadius: 20), fill: primary ? Color(hex: 0x5584FB) : rgba(255, 255, 255, 0.16), tint: primary ? Ag.brand.opacity(0.9) : nil, interactive: true)
            .agTap(onClick)
    }
}
