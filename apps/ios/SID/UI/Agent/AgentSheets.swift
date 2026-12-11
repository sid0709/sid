import SwiftUI
import UIKit

// The bottom sheet of the home and the small parts its contents share.

/// The sheet of the home. It slides up over the scrim, is pulled down by its grab handle, and wraps its content in a
/// vertical scroll that is as tall as the content, up to 88% of the home (84% and a floating card on a wide screen).
struct SheetHost: View {
    @ObservedObject var st: AgentState
    let wide: Bool
    let navBottom: CGFloat
    /// Where the top of the keyboard is (screen points); the sheet rests on it so a text field is never hidden.
    @State private var keyboardTop: CGFloat = .infinity

    init(st: AgentState, wide: Bool, navBottom: CGFloat) {
        self.st = st
        self.wide = wide
        self.navBottom = navBottom
    }

    var body: some View {
        GeometryReader { geo in
            let open = st.sheet != nil
            let lift = max(0, geo.frame(in: .global).maxY - keyboardTop)
            let cap = min(geo.size.height * (wide ? 0.84 : 0.88), geo.size.height - lift - 24)
            // the glass sheet of iOS 26 rises with a spring; before that it slides as it always did
            let rise: Animation = SidGlassSystem.isLiquid ? Animation.spring(response: 0.5, dampingFraction: 0.86) : Animation.agEase(0.42)
            ZStack(alignment: .bottom) {
                if let kind = st.sheet {
                    SheetPanel(st: st, kind: kind, wide: wide, navBottom: navBottom, maxHeight: cap, maxWidth: geo.size.width, lift: lift)
                        .transition(.move(edge: .bottom).combined(with: .offset(y: 40)))
                }
            }
            .frame(width: geo.size.width, height: geo.size.height, alignment: .bottom)
            .animation(open ? rise : Animation.agEase(0.32), value: open)
        }
        .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardWillChangeFrameNotification)) { note in
            guard let end = (note.userInfo?[UIResponder.keyboardFrameEndUserInfoKey] as? NSValue)?.cgRectValue else { return }
            let seconds = (note.userInfo?[UIResponder.keyboardAnimationDurationUserInfoKey] as? Double) ?? 0.25
            withAnimation(.easeInOut(duration: seconds)) { keyboardTop = end.minY }
        }
    }
}

private struct SheetHeightKey: PreferenceKey {
    static var defaultValue: CGFloat = 0
    static func reduce(value: inout CGFloat, nextValue: () -> CGFloat) { value = nextValue() }
}

/// The sheet itself: the grab handle on top, the content under it. [kind] is what it shows.
private struct SheetPanel: View {
    @ObservedObject var st: AgentState
    let kind: AgSheet
    let wide: Bool
    let navBottom: CGFloat
    let maxHeight: CGFloat
    let maxWidth: CGFloat
    let lift: CGFloat

    @State private var drag: CGFloat = 0
    @State private var lastY: CGFloat? = nil
    @State private var contentHeight: CGFloat = 0
    @GestureState private var pulling = false

    private let threshold: CGFloat = 90

    var body: some View {
        let shape = UnevenRoundedRectangle(
            topLeadingRadius: 28, bottomLeadingRadius: wide ? 28 : 0,
            bottomTrailingRadius: wide ? 28 : 0, topTrailingRadius: 28
        )
        let room = max(0, maxHeight - 28)
        VStack(spacing: 0) {
            grab
            ScrollView(.vertical, showsIndicators: false) {
                VStack(alignment: .leading, spacing: 14) { SheetBody(st: st, kind: kind) }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.horizontal, 16)
                    .padding(.bottom, (lift > 0 ? 0 : navBottom) + 22)
                    .background(GeometryReader { g in Color.clear.preference(key: SheetHeightKey.self, value: g.size.height) })
            }
            .frame(height: contentHeight > 0 ? min(contentHeight, room) : room)
            .animation(nil, value: contentHeight)
            .onPreferenceChange(SheetHeightKey.self) { contentHeight = $0 }
        }
        // what is inside is over a pane of glass on iOS 26: its cards are frosted plates, not glass again
        .environment(\.agOnGlass, true)
        .frame(maxWidth: wide ? min(520, maxWidth) : .infinity)
        .clipShape(shape)
        .modifier(AgSheetSurface(shape: shape))
        .offset(y: drag)
        .padding(.bottom, (wide ? 18 : 0) + lift)
    }

    /// The handle: 28pt tall, a 40 x 5 bar. Dragging it down far enough closes the sheet.
    private var grab: some View {
        RoundedRectangle(cornerRadius: 3)
            .fill(rgba(150, 180, 255, 0.35))
            .frame(width: 40, height: 5)
            .frame(maxWidth: .infinity)
            .frame(height: 28)
            .contentShape(Rectangle())
            .gesture(
                DragGesture(minimumDistance: 0)
                    .updating($pulling) { _, state, _ in state = true }
                    .onChanged { v in
                        let y = v.translation.height
                        drag = max(0, drag + (y - (lastY ?? 0)))
                        lastY = y
                    }
                    .onEnded { _ in
                        lastY = nil
                        if drag > threshold { st.sheet = nil } else { drag = 0 }
                    }
            )
            .onChange(of: pulling) { _, now in
                if !now {
                    lastY = nil
                    if drag <= threshold { drag = 0 }
                }
            }
    }
}

/// What a sheet shows, by kind.
private struct SheetBody: View {
    @ObservedObject var st: AgentState
    let kind: AgSheet

    var body: some View {
        switch kind {
        case .where_(let threadIndex, let mission): WhereSheet(st: st, threadIndex: threadIndex, mission: mission)
        case .node(let id): NodeSheet(st: st, id: id)
        case .memory: MemorySheet(st: st)
        case .memEdit(let id): MemEditSheet(st: st, id: id)
        case .detail(let m): DetailSheet(st: st, m0: m)
        case .help: HelpSheet()
        case .intro: IntroSheet(st: st)
        case .modes: ModesSheet(st: st)
        case .confirm(let label, let onOk): ConfirmSheet(st: st, label: label, onOk: onOk)
        }
    }
}

// MARK: - shared parts

/// `.sh-t`: the title of a sheet, with a quieter word after it and a line under it.
struct ShTitle: View {
    let title: String
    var small: String? = nil
    var sub: String? = nil

    init(title: String, small: String? = nil, sub: String? = nil) {
        self.title = title
        self.small = small
        self.sub = sub
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            AgRich(heading, size: 21, color: Ag.ink, lh: 1.3)
            if let sub { AgText(sub, size: 14, color: Ag.muted, lh: 1.55) }
        }
        .padding(.top, 2)
    }

    private var heading: AttributedString {
        var a = AttributedString(title)
        a.font = agFont(21, 700)
        a.tracking = -0.02 * 21
        if let small {
            var s = AttributedString("  \(small)")
            s.font = agFont(14, 600)
            s.foregroundColor = Ag.muted
            s.tracking = -0.02 * 14
            a += s
        }
        return a
    }
}

/// `.ag-h5` and what follows it, kept closer together than the sheet's usual rhythm.
struct ShGroup<Content: View>: View {
    let title: String
    let content: () -> Content

    init(title: String, @ViewBuilder content: @escaping () -> Content) {
        self.title = title
        self.content = content
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            AgText(title, size: 12.5, weight: 700, color: Ag.muted, lh: 1.3, ls: 0.04)
                .padding(.horizontal, 2)
            content()
        }
        .padding(.top, 4)
    }
}

struct Fine: View {
    let icon: String
    let text: String

    init(icon: String, text: String) {
        self.icon = icon
        self.text = text
    }

    var body: some View {
        HStack(alignment: .top, spacing: 8) {
            AgIcon(icon, size: 15, tint: Ag.muted).padding(.top, 1)
            AgText(text, size: 12.5, color: Ag.muted, lh: 1.5).frame(maxWidth: .infinity, alignment: .leading)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// `.nc-b .btn`: a full-width sheet button.
struct NcBtn: View {
    let label: String
    let onClick: () -> Void
    var kind: AgBtnKind = .normal
    var icon: String? = nil

    init(label: String, onClick: @escaping () -> Void, kind: AgBtnKind = .normal, icon: String? = nil) {
        self.label = label
        self.onClick = onClick
        self.kind = kind
        self.icon = icon
    }

    var body: some View {
        AgBtn(label, kind: kind, icon: icon, height: 50, radius: 15, size: 15, iconSize: 19, fill: true, action: onClick)
    }
}

struct NcBtns<Content: View>: View {
    let content: () -> Content

    init(@ViewBuilder content: @escaping () -> Content) { self.content = content }

    var body: some View {
        VStack(spacing: 10) { content() }
    }
}

/// `.pc` without an icon: a small plain chip.
struct PlainChip: View {
    let text: String

    init(text: String) { self.text = text }

    var body: some View {
        AgText(text, size: 12, weight: 650, color: Color(hex: 0xCBD7F2), lh: 1.2, maxLines: 1)
            .padding(.horizontal, 10)
            .frame(height: 28)
            .background(RoundedRectangle(cornerRadius: 14).fill(rgba(255, 255, 255, 0.07)))
    }
}

/// `.ag-rad`: a choice with an icon, two lines of text and a radio on the right.
struct Rad: View {
    let icon: String
    let title: String
    let sub: String
    let on: Bool
    let onClick: () -> Void
    var extra: String? = nil
    var dis = false

    init(icon: String, title: String, sub: String, on: Bool, onClick: @escaping () -> Void, extra: String? = nil, dis: Bool = false) {
        self.icon = icon
        self.title = title
        self.sub = sub
        self.on = on
        self.onClick = onClick
        self.extra = extra
        self.dis = dis
    }

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 18)
        HStack(spacing: 12) {
            AgIcon(icon, size: 22, tint: Ag.accent)
            VStack(alignment: .leading, spacing: 1) {
                AgText(title, size: 15, weight: 700, lh: 1.4)
                AgText(sub, size: 12.5, color: Ag.muted, lh: 1.4)
                if let extra { AgText(extra, size: 12.5, color: Ag.softText, lh: 1.4).padding(.top, 2) }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            radio
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 12)
        .frame(maxWidth: .infinity)
        .agPlate(shape, fill: on ? mix(Ag.brand, Ag.wash, 0.18) : Ag.wash)
        .overlay(shape.strokeBorder(on ? rgba(143, 173, 255, 0.75) : Ag.line, lineWidth: on ? 1.8 : 1))
        .opacity(dis ? 0.5 : 1)
        .agTap(scale: 0.98, onClick)
    }

    private var radio: some View {
        ZStack {
            Circle().fill(on ? Ag.brand : Color.clear)
            Circle().strokeBorder(on ? Ag.brand : Ag.line, lineWidth: 2)
            if on { Circle().fill(Color.white).frame(width: 8, height: 8) }
        }
        .frame(width: 22, height: 22)
    }
}

/// `.ag-row`: a line with a title, a note and a switch.
struct SwitchRow: View {
    let title: String
    let note: String
    let on: Bool
    let onChange: (Bool) -> Void

    init(title: String, note: String, on: Bool, onChange: @escaping (Bool) -> Void) {
        self.title = title
        self.note = note
        self.on = on
        self.onChange = onChange
    }

    var body: some View {
        HStack(spacing: 12) {
            VStack(alignment: .leading, spacing: 0) {
                AgText(title, size: 14.5, weight: 700, lh: 1.4)
                AgText(note, size: 12.5, color: Ag.muted, lh: 1.4)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            AgSwitch(on: on, onChange: onChange)
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 12)
        .frame(maxWidth: .infinity)
        .agPlate(RoundedRectangle(cornerRadius: 18), fill: Ag.wash)
    }
}

struct ConfirmSheet: View {
    let st: AgentState
    let label: String
    let onOk: () -> Void

    init(st: AgentState, label: String, onOk: @escaping () -> Void) {
        self.st = st
        self.label = label
        self.onOk = onOk
    }

    var body: some View {
        ShTitle(title: "Do you want to \(label.lowercased())?", sub: "Some things can't be undone. Please check once more.")
        NcBtns {
            NcBtn(label: label, onClick: { st.sheet = nil; onOk() }, kind: .primary)
            NcBtn(label: "Go back", onClick: { st.sheet = nil })
        }
    }
}
