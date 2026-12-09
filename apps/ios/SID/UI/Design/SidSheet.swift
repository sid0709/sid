import SwiftUI
import UIKit

// The design's bottom sheet (`.sheet` and `.scrim` in the prototype's overlays.css): a rounded panel on the `sheet`
// colour that rises over a scrim, with a grab handle. Every screen that raises a panel from the bottom uses it, so they
// all look and move alike; the Android app has the same (`SidSheet.kt`). There are two ways to put one on a screen:
//
//   .sidSheet(isPresented: $open) { ... }      the sheet is up while `open` is true
//   if open { SidSheet(onDismiss: { open = false }) { ... } }      the sheet is up while it is in the view tree
//
// Build the content from `SheetButton` and the parts in SheetParts.swift and SheetControls.swift. Put either at the
// root of a screen (an overlay or the top of a ZStack): the sheet covers the space its parent gives it. A sheet made
// with `dismissible: false` ignores the scrim, the handle and VoiceOver's escape: only its own buttons close it.

/// The numbers of the sheet's size and motion, from the CSS.
private enum SheetMetrics {
    /// `.sheet` slides in and out in .42 s on `--ease`; `.scrim` fades in .3 s.
    static let slideSeconds = 0.42
    static let fadeSeconds = 0.3
    /// Where a hidden sheet waits: a little more than its own height below the screen (`translateY(104%)`).
    static let hidden: CGFloat = 1.04
    /// A drag past this share of the sheet's height, or a flick faster than `flick` points a second, closes it.
    static let dismissShare: CGFloat = 0.28
    static let flick: CGFloat = 600
    /// The sheet is as tall as its content up to this share of the screen, then it scrolls (`max-height: 88%`).
    static let tallest: CGFloat = 0.88
    /// The grab handle's strip (`.sheet-grab`), and the corners of the panel.
    static let grab: CGFloat = 28
    static let radius: CGFloat = 28
    /// From this width on the sheet is a card of its own width, floating above the bottom edge (a tablet).
    static let wideFrom: CGFloat = 700
    static let wideWidth: CGFloat = 560
    static let wideGap: CGFloat = 18
}

extension Animation {
    /// A CSS `transition` with no timing function: the default `ease`, cubic-bezier(.25,.1,.25,1).
    static func cssEase(_ seconds: Double) -> Animation { .timingCurve(0.25, 0.1, 0.25, 1, duration: seconds) }
}

extension View {
    /// Raises `content` as the design's bottom sheet over this view while `isPresented` is true. The sheet is as tall as
    /// its content up to 88 % of the screen, then scrolls. A tap on the scrim, or a drag of the handle or of a header
    /// that calls `sheetDraggable()`, closes it: it slides away and then sets `isPresented` to false. Setting
    /// `isPresented` to false from outside slides it away as well, showing the content it had until then. With
    /// `dismissible` false none of those closes it, nor does VoiceOver's escape: only a button inside (`sheetDismiss`)
    /// or the owner setting `isPresented` does. `label` is what VoiceOver says of the panel.
    func sidSheet<Content: View>(
        isPresented: Binding<Bool>, dismissible: Bool = true, label: String? = nil, @ViewBuilder content: @escaping () -> Content
    ) -> some View {
        overlay {
            SidSheetHost(
                wanted: isPresented.wrappedValue, dismissible: dismissible, label: label,
                onClose: { then in
                    isPresented.wrappedValue = false
                    then?()
                },
                content: content)
        }
    }
}

/// A sheet that is up for as long as it is in the view tree: it slides in when it appears and, once the person has closed
/// it (scrim, handle, header, or `sheetDismiss()` from inside), slides away and calls `onDismiss` so the owner takes it
/// out. `sheetDismiss(then:)` runs `then` instead of `onDismiss`, as the Android `SheetState.dismiss(then)` does. With
/// `dismissible` false the scrim, the handle and VoiceOver's escape do nothing; only `sheetDismiss` closes it.
struct SidSheet<Content: View>: View {
    let onDismiss: () -> Void
    var dismissible: Bool
    var label: String?
    @ViewBuilder let content: () -> Content

    init(onDismiss: @escaping () -> Void, dismissible: Bool = true, label: String? = nil, @ViewBuilder content: @escaping () -> Content) {
        self.onDismiss = onDismiss
        self.dismissible = dismissible
        self.label = label
        self.content = content
    }

    var body: some View {
        SidSheetHost(
            wanted: true, dismissible: dismissible, label: label,
            onClose: { then in if let then { then() } else { onDismiss() } }, content: content)
    }
}

// MARK: - closing from inside

/// What a part of a sheet calls to close it the way the sheet's own gestures do: slide away, then tell the owner. With
/// `then`, that closure is run in place of telling the owner (a button that answers a question does both in one).
struct SheetDismiss {
    fileprivate let action: (_ then: (() -> Void)?) -> Void

    func callAsFunction(then: (() -> Void)? = nil) { action(then) }
}

private struct SheetDismissKey: EnvironmentKey {
    static let defaultValue = SheetDismiss { then in then?() }
}

/// What a header does to pull its sheet down (the design's `.sh-h`). A sheet that is not `dismissible` has none.
struct SheetDrag {
    fileprivate let changed: (DragGesture.Value) -> Void
    fileprivate let ended: (DragGesture.Value) -> Void
}

private struct SheetDragKey: EnvironmentKey {
    static let defaultValue: SheetDrag? = nil
}

extension EnvironmentValues {
    /// `@Environment(\.sheetDismiss) var dismiss`, then `dismiss()` or `dismiss(then: { ... })`: closes the sheet this
    /// view is in. Outside a sheet it only runs the closure.
    var sheetDismiss: SheetDismiss {
        get { self[SheetDismissKey.self] }
        set { self[SheetDismissKey.self] = newValue }
    }

    fileprivate var sheetDrag: SheetDrag? {
        get { self[SheetDragKey.self] }
        set { self[SheetDragKey.self] = newValue }
    }
}

extension View {
    /// Lets a drag on this part of a sheet (its header) pull the sheet down, like the grab handle does.
    func sheetDraggable() -> some View { modifier(SheetDraggable(minimumDistance: 6)) }

    fileprivate func sheetGrabbable() -> some View { modifier(SheetDraggable(minimumDistance: 0)) }
}

private struct SheetDraggable: ViewModifier {
    @Environment(\.sheetDrag) private var sheetDrag
    let minimumDistance: CGFloat

    func body(content: Content) -> some View {
        // The sheet moves under the finger, so the finger is followed in the screen's own coordinates. Without a sheet
        // to pull (or one that cannot be dismissed) the gesture is left off, and what is under it keeps its own.
        content.gesture(
            DragGesture(minimumDistance: minimumDistance, coordinateSpace: .global)
                .onChanged { sheetDrag?.changed($0) }
                .onEnded { sheetDrag?.ended($0) },
            including: sheetDrag == nil ? .subviews : .all
        )
    }
}

// MARK: - the host

/// The content the owner last built while it wanted the sheet, kept so that the sheet does not change under the finger
/// while it slides away (the owner has usually cleared what it showed by then).
private final class SheetMemory {
    var content: AnyView?
}

/// Follows a finger to tell how fast it was going when it let go (a drag gesture does not say before iOS 18).
private final class SheetFinger {
    private var start: CGPoint?
    private var y: CGFloat = 0
    private var time: Date?
    private var speed: CGFloat = 0

    /// Takes the finger to where `value` says at its time and says how far it has moved since the last time.
    func move(_ value: DragGesture.Value) -> CGFloat {
        if value.startLocation != start {
            start = value.startLocation
            y = 0
            time = nil
            speed = 0
        }
        let newY = value.translation.height
        let step = newY - y
        if let before = time, value.time > before { speed = 0.5 * speed + 0.5 * step / CGFloat(value.time.timeIntervalSince(before)) }
        y = newY
        time = value.time
        return step
    }

    /// The speed down the screen when the finger lifts at `value`'s time: none if it had been still for a moment.
    func release(_ value: DragGesture.Value) -> CGFloat {
        defer { start = nil }
        guard let last = time, value.time.timeIntervalSince(last) < 0.1 else { return 0 }
        return speed
    }
}

private struct SheetPanelHeightKey: PreferenceKey {
    static var defaultValue: CGFloat = 0
    static func reduce(value: inout CGFloat, nextValue: () -> CGFloat) { value = nextValue() }
}

private struct SheetContentHeightKey: PreferenceKey {
    static var defaultValue: CGFloat = 0
    static func reduce(value: inout CGFloat, nextValue: () -> CGFloat) { value = nextValue() }
}

/// The sheet over its owner: the scrim, the panel and everything that moves them. `wanted` is whether the owner wants the
/// sheet up; `dismissible` whether the scrim, the handle and the escape gesture may close it; `onClose` is told when the
/// person has closed it and it has slid away (with the closure `sheetDismiss(then:)` was given, if any).
private struct SidSheetHost<Content: View>: View {
    @Environment(\.sid) private var sid
    let wanted: Bool
    let dismissible: Bool
    let label: String?
    let onClose: (_ then: (() -> Void)?) -> Void
    let content: () -> Content

    /// The sheet is in the tree: from the moment it is asked for until it has slid away.
    @State private var shown = false
    /// It waits to be measured before it slides in, so that it rises from where it really is tall.
    @State private var entering = false
    /// It is on its way out and takes no more input.
    @State private var leaving = false
    /// How far down it is as a share of its own height, and how far a finger has pulled it on top of that.
    @State private var slide = SheetMetrics.hidden
    @State private var drag: CGFloat = 0
    @State private var fade = 0.0
    @State private var panelHeight: CGFloat = 0
    @State private var contentHeight: CGFloat = 0
    /// Where the top of the keyboard is (screen points); the sheet rests on it so a text field is never hidden.
    @State private var keyboardTop = CGFloat.infinity
    /// Counts the leaves, so that the end of an older one does not close a sheet that came back.
    @State private var turn = 0
    @State private var memory = SheetMemory()
    @State private var finger = SheetFinger()

    var body: some View {
        GeometryReader { screen in
            let wide = screen.size.width >= SheetMetrics.wideFrom
            let lift = max(0, screen.frame(in: .global).maxY - keyboardTop)
            let tallest = min(screen.size.height * SheetMetrics.tallest, screen.size.height - lift - 24)
            ZStack(alignment: .bottom) {
                if shown {
                    scrim
                    panel(wide: wide, lift: lift, room: max(0, tallest - SheetMetrics.grab), size: screen.size)
                }
            }
            .frame(width: screen.size.width, height: screen.size.height, alignment: .bottom)
        }
        .ignoresSafeArea()
        .allowsHitTesting(shown)
        .onChange(of: wanted, initial: true) { _, now in
            if now { enter() } else { leave(then: nil) }
        }
        .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardWillChangeFrameNotification)) { note in
            guard let end = (note.userInfo?[UIResponder.keyboardFrameEndUserInfoKey] as? NSValue)?.cgRectValue else { return }
            let seconds = (note.userInfo?[UIResponder.keyboardAnimationDurationUserInfoKey] as? Double) ?? 0.25
            withAnimation(.easeInOut(duration: seconds)) { keyboardTop = end.minY }
        }
    }

    // MARK: pieces

    /// `.scrim`: the scrim colour over everything; it thins out while the sheet is pulled down.
    private var scrim: some View {
        let pulled = min(1, max(0, drag / max(1, panelHeight)))
        return sid.scrim
            .opacity(fade * (1 - pulled))
            .ignoresSafeArea()
            .contentShape(Rectangle())
            .onTapGesture { close() }
            .accessibilityElement()
            .accessibilityLabel(t("common_close"))
            .accessibilityAddTraits(.isButton)
            .accessibilityHidden(!dismissible)
    }

    private func panel(wide: Bool, lift: CGFloat, room: CGFloat, size: CGSize) -> some View {
        let shape = UnevenRoundedRectangle(
            topLeadingRadius: SheetMetrics.radius, bottomLeadingRadius: wide ? SheetMetrics.radius : 0,
            bottomTrailingRadius: wide ? SheetMetrics.radius : 0, topTrailingRadius: SheetMetrics.radius)
        // `--sb`: the system bar below but at least 8, and 20 more under the last row; the keyboard replaces the bar.
        let below = wide ? 20 : 20 + (lift > 0 ? 8 : max(sheetBottomInset(), 8))
        return VStack(spacing: 0) {
            grabHandle
            ScrollView(.vertical, showsIndicators: false) {
                VStack(alignment: .leading, spacing: 0) { current }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.horizontal, 16)
                    .padding(.bottom, below)
                    .background(GeometryReader { Color.clear.preference(key: SheetContentHeightKey.self, value: $0.size.height) })
            }
            .scrollBounceBehavior(.basedOnSize)
            .frame(height: contentHeight > 0 ? min(contentHeight, room) : room)
            .animation(nil, value: contentHeight)
            .onPreferenceChange(SheetContentHeightKey.self) { measured in
                contentHeight = measured
                if entering && measured > 0 { slideIn() }
            }
        }
        .frame(maxWidth: wide ? min(SheetMetrics.wideWidth, size.width) : .infinity)
        .background {
            shape.fill(sid.sheet)
                .agShadow(Color.black.opacity(0.22), blur: 44, y: -12)
                .overlay(GeometryReader { Color.clear.preference(key: SheetPanelHeightKey.self, value: $0.size.height) })
        }
        .onPreferenceChange(SheetPanelHeightKey.self) { panelHeight = $0 }
        .contentShape(Rectangle())
        // A tap on the sheet is not a tap on the scrim behind it.
        .onTapGesture {}
        .environment(\.sheetDrag, dismissible ? SheetDrag(changed: dragChanged, ended: dragEnded) : nil)
        .environment(\.sheetDismiss, SheetDismiss { then in leave(then: { onClose(then) }) })
        .accessibilityElement(children: .contain)
        .accessibilityLabel(label ?? "")
        .accessibilityAddTraits(.isModal)
        // Also when it cannot be dismissed: the gesture is taken here and not left to close what is behind the sheet.
        .accessibilityAction(.escape) { close() }
        // Until the panel has been measured, the screen's height stands for it: far enough to be out of sight.
        .offset(y: slide * (panelHeight > 0 ? panelHeight : size.height) + drag)
        .allowsHitTesting(!leaving)
        .padding(.bottom, (wide ? SheetMetrics.wideGap : 0) + lift)
    }

    /// `.sheet-grab`: a 28 pt strip with a 40 x 5 bar in it; a drag on it pulls the sheet down.
    private var grabHandle: some View {
        RoundedRectangle(cornerRadius: 3)
            .fill(sid.muted.opacity(0.5))
            .frame(width: 40, height: 5)
            .frame(maxWidth: .infinity)
            .frame(height: SheetMetrics.grab)
            .contentShape(Rectangle())
            .sheetGrabbable()
            .accessibilityHidden(true)
    }

    /// What the sheet shows: what the owner builds now, or what it built last once it has stopped wanting the sheet.
    private var current: AnyView {
        if wanted { memory.content = AnyView(content()) }
        return memory.content ?? AnyView(EmptyView())
    }

    // MARK: motion

    private func enter() {
        if shown {
            // It was on its way out and is wanted again: bring it back from where it is.
            turn += 1
            leaving = false
            slideIn()
            return
        }
        drag = 0
        slide = SheetMetrics.hidden
        fade = 0
        contentHeight = 0
        leaving = false
        entering = true
        shown = true
    }

    private func slideIn() {
        entering = false
        withAnimation(.cssEase(SheetMetrics.fadeSeconds)) { fade = 1 }
        withAnimation(.agEase(SheetMetrics.slideSeconds)) { slide = 0 }
    }

    /// The scrim, the handle, a header or the escape gesture asks for the sheet to go: it slides away and then the owner is
    /// told. A sheet that is not `dismissible` stays.
    private func close() {
        guard dismissible else { return }
        leave(then: { onClose(nil) })
    }

    /// Slides the sheet away, then runs `then`. Does nothing for a sheet that is not there or is already going.
    private func leave(then: (() -> Void)?) {
        guard shown, !leaving else { return }
        // A text field in the sheet gives up the keyboard now, so that it does not stay up under a sheet that is leaving.
        UIApplication.shared.sendAction(#selector(UIResponder.resignFirstResponder), to: nil, from: nil, for: nil)
        if entering {
            // It was never seen: nothing to slide.
            entering = false
            shown = false
            then?()
            return
        }
        leaving = true
        turn += 1
        let mine = turn
        // A drag may have left the sheet part of the way down: carry on from there.
        slide += drag / max(panelHeight, 1)
        drag = 0
        withAnimation(.cssEase(SheetMetrics.fadeSeconds)) { fade = 0 }
        withAnimation(.agEase(SheetMetrics.slideSeconds), completionCriteria: .logicallyComplete) {
            slide = SheetMetrics.hidden
        } completion: {
            guard turn == mine else { return }
            shown = false
            leaving = false
            then?()
        }
    }

    // MARK: dragging

    private func dragChanged(_ value: DragGesture.Value) {
        let step = finger.move(value)
        guard !leaving else { return }
        drag = max(0, drag + step)
    }

    private func dragEnded(_ value: DragGesture.Value) {
        let speed = finger.release(value)
        guard !leaving else { return }
        if drag > panelHeight * SheetMetrics.dismissShare || speed > SheetMetrics.flick {
            close()
        } else {
            withAnimation(.agEase(SheetMetrics.slideSeconds)) { drag = 0 }
        }
    }
}

// MARK: - the button

/// What a pressed button does in the design: `filter: brightness(.94)`, the whole button 6 % darker.
struct SheetPress: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label.colorMultiply(configuration.isPressed ? Color(white: 0.94) : .white)
    }
}

/// A full-width button of a sheet (`.btn`, `.btn.pri`, `.btn.dng`): 50 pt tall, 15 pt corners, bold text, and an optional
/// icon before it. Plain is the wash colour, primary the accent colour, danger is plain with the danger colour as ink.
/// A button under `.disabled(true)` is dimmed to 40 %.
struct SheetButton: View {
    enum Kind { case plain, primary, danger }

    @Environment(\.sid) private var sid
    @Environment(\.isEnabled) private var enabled
    private let title: String
    private let kind: Kind
    private let icon: String?
    private let action: () -> Void

    init(_ title: String, kind: Kind = .plain, icon: String? = nil, action: @escaping () -> Void) {
        self.title = title
        self.kind = kind
        self.icon = icon
        self.action = action
    }

    private var ink: Color {
        switch kind {
        case .primary: return sid.onAccent
        case .danger: return sid.danger
        case .plain: return sid.ink
        }
    }

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 15)
        Button(action: action) {
            HStack(spacing: 8) {
                if let icon { SidIcon(icon, tint: ink) }
                Text(title)
                    .font(agFont(14, 700))
                    .foregroundStyle(ink)
                    .lineLimit(1)
            }
            .frame(maxWidth: .infinity)
            .frame(height: 50)
            .background(kind == .primary ? sid.accent : sid.wash, in: shape)
            .contentShape(shape)
        }
        .buttonStyle(SheetPress())
        .opacity(enabled ? 1 : 0.4)
    }
}
