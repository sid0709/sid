import SwiftUI
import UIKit

// The parts the bars are made of: the bar that slides away, the buttons of the toolbar and the toolbar itself. The Android
// app has the same (`PhoneChrome.kt`).

/// One page the back button's long press can jump to: its name, its host, and how many steps back it is (negative).
struct HistoryStop: Identifiable {
    let title: String
    let host: String
    let offset: Int

    var id: Int { offset }
}

/// Lays out a bar that slides away: its content keeps its natural size and sticks to the edge it leaves by, while the room
/// it takes shrinks from that size to nothing. `shown` is how much of it is there, 0 to 1; it animates with the layout, so
/// the page beside it follows the bar all the way.
private struct SlideLayout: Layout {
    var shown: CGFloat
    let onTop: Bool

    var animatableData: CGFloat {
        get { shown }
        set { shown = newValue }
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        guard let content = subviews.first else { return .zero }
        let natural = content.sizeThatFits(ProposedViewSize(width: proposal.width, height: nil))
        return CGSize(width: proposal.width ?? natural.width, height: natural.height * shown)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        guard let content = subviews.first else { return }
        let natural = content.sizeThatFits(ProposedViewSize(width: bounds.width, height: nil))
        let top = onTop ? bounds.maxY - natural.height : bounds.minY
        content.place(
            at: CGPoint(x: bounds.minX, y: top), anchor: .topLeading,
            proposal: ProposedViewSize(width: bounds.width, height: natural.height))
    }
}

/// A bar that slides away (up for the one on top, down for the one at the bottom) and back, on the chrome colour with the
/// hairline on the side of the page. `container` is that colour, and `line` draws the hairline: the address that is being
/// typed sits on the page's own ground, without one. The bar keeps its natural height while it is there; the page takes the
/// room it leaves.
struct SlideBar<Content: View>: View {
    @Environment(\.sid) private var sid
    let visible: Bool
    let onTop: Bool
    let container: Color?
    let line: Bool
    @ViewBuilder let content: () -> Content

    init(visible: Bool, onTop: Bool, container: Color? = nil, line: Bool = true, @ViewBuilder content: @escaping () -> Content) {
        self.visible = visible
        self.onTop = onTop
        self.container = container
        self.line = line
        self.content = content
    }

    var body: some View {
        SlideLayout(shown: visible ? 1 : 0, onTop: onTop) {
            VStack(spacing: 0) {
                // (on iOS 26 the bar has no hairline: what is on it is glass)
                if line && !onTop && !SidGlassSystem.isLiquid { sid.line.frame(height: 1) }
                content()
                if line && onTop && !SidGlassSystem.isLiquid { sid.line.frame(height: 1) }
            }
            .frame(maxWidth: .infinity)
            .background {
                // The bar is the chrome colour over a blur of the page behind it (`backdrop-filter: blur(24px)`); while an
                // address is typed it is the page's own ground, with nothing behind it to show. On iOS 26 it has no ground of
                // its own: the page runs behind it and what it holds (the address pill, the toolbar) is Liquid Glass.
                if let container {
                    container
                } else if !SidGlassSystem.isLiquid {
                    ZStack {
                        Rectangle().fill(.ultraThinMaterial)
                        sid.chrome
                    }
                }
            }
            .animation(.easeInOut(duration: 0.2), value: container != nil)
        }
        .clipped()
        .animation(.chromeEase(0.34), value: visible)
        .allowsHitTesting(visible)
        .accessibilityHidden(!visible)
    }
}

/// What a touch on a button of the bars turns into: a tap, or, when there is a long press, a press that stayed.
private struct ToolTouch: ViewModifier {
    @Binding var pressed: Bool
    let onClick: () -> Void
    let onLongClick: (() -> Void)?
    @State private var touch = Touch.idle
    @State private var timer: Task<Void, Never>?
    @GestureState private var down = false

    private enum Touch { case idle, pending, longPressed, cancelled }

    /// How long a touch stays still before it is a long press, and how far it may wander and still be a tap.
    private static let longPress: Duration = .milliseconds(480)
    private static let slop: CGFloat = 10

    func body(content: Content) -> some View {
        content
            .contentShape(Rectangle())
            .gesture(
                DragGesture(minimumDistance: 0)
                    .updating($down) { _, state, _ in state = true }
                    .onChanged(changed)
                    .onEnded { _ in ended() }
            )
            // A touch that the system takes away ends without `onEnded`.
            .onChange(of: down) { _, isDown in
                if !isDown { lost() }
            }
    }

    private func changed(_ value: DragGesture.Value) {
        switch touch {
        case .idle:
            touch = .pending
            pressed = true
            guard let onLongClick else { return }
            timer = Task { @MainActor in
                try? await Task.sleep(for: Self.longPress)
                guard !Task.isCancelled, touch == .pending else { return }
                touch = .longPressed
                pressed = false
                sidHaptic(.medium)
                onLongClick()
            }
        case .pending:
            guard hypot(value.translation.width, value.translation.height) > Self.slop else { return }
            timer?.cancel()
            touch = .cancelled
            pressed = false
        case .longPressed, .cancelled:
            break
        }
    }

    private func ended() {
        timer?.cancel()
        let was = touch
        touch = .idle
        pressed = false
        if was == .pending { onClick() }
    }

    private func lost() {
        guard touch != .idle else { return }
        timer?.cancel()
        touch = .idle
        pressed = false
    }
}

/// A button of the bars (`.tb`): a press shrinks it and lights a rounded patch behind the icon, a dimmed one is
/// unavailable but still answers, and a long press can open a menu (which VoiceOver offers as an action named
/// `longClickLabel`). It takes the width its parent gives it.
struct ToolButton<Content: View>: View {
    @Environment(\.sid) private var sid
    let description: String
    let dimmed: Bool
    let onClick: () -> Void
    let longClickLabel: String?
    let onLongClick: (() -> Void)?
    @ViewBuilder let content: () -> Content
    @State private var pressed = false

    init(
        description: String, dimmed: Bool, onClick: @escaping () -> Void, longClickLabel: String? = nil,
        onLongClick: (() -> Void)? = nil, @ViewBuilder content: @escaping () -> Content
    ) {
        self.description = description
        self.dimmed = dimmed
        self.onClick = onClick
        self.longClickLabel = longClickLabel
        self.onLongClick = onLongClick
        self.content = content
    }

    var body: some View {
        ZStack {
            if SidGlassSystem.isLiquid {
                // iOS 26: the patch is a lens of glass that pops under the finger and goes when it lifts
                Group {
                    if pressed {
                        Color.clear
                            .sidGlass(RoundedRectangle(cornerRadius: 14, style: .continuous), fallback: .clear, tint: sid.accent.opacity(0.22), interactive: false)
                            .padding(.horizontal, 8)
                            .padding(.vertical, 5)
                            .transition(.scale(scale: 0.7).combined(with: .opacity))
                    }
                }
                .animation(.chromeSpring(0.28), value: pressed)
            } else {
                RoundedRectangle(cornerRadius: 14, style: .continuous)
                    .fill(sid.pill)
                    .padding(.horizontal, 8)
                    .padding(.vertical, 5)
                    .opacity(pressed ? 1 : 0)
                    .animation(.easeOut(duration: 0.15), value: pressed)
            }
            content()
        }
        .frame(maxWidth: .infinity)
        .frame(height: 52)
        .scaleEffect(pressed ? 0.93 : 1)
        .animation(.chromeEase(0.14), value: pressed)
        .opacity(dimmed ? 0.32 : 1)
        .animation(.easeInOut(duration: 0.2), value: dimmed)
        .modifier(ToolTouch(pressed: $pressed, onClick: onClick, onLongClick: onLongClick))
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(description)
        .accessibilityAddTraits(.isButton)
        .accessibilityAction(.default, onClick)
        .accessibilityActions {
            if let longClickLabel, let onLongClick { Button(longClickLabel, action: onLongClick) }
        }
    }
}

/// The tab count in a rounded square (`.tabbox`), which pops a little when the count changes.
struct TabBox: View {
    @Environment(\.sid) private var sid
    let count: Int

    var body: some View {
        ChromeText(count > 99 ? t("browser_many_tabs") : "\(count)", 12, weight: 750, line: 1, maxLines: 1, align: .center, tabular: true)
            .frame(width: 26, height: 26)
            .overlay(RoundedRectangle(cornerRadius: 8, style: .continuous).strokeBorder(sid.ink, lineWidth: 2))
            .keyframeAnimator(initialValue: 1.0, trigger: count) { box, scale in
                box.scaleEffect(scale)
            } keyframes: { _ in
                KeyframeTrack {
                    CubicKeyframe(1.22, duration: 0.144)
                    CubicKeyframe(1, duration: 0.216)
                }
            }
    }
}

/// Back, forward, new tab, tabs and menu. A long press on back lists the pages behind it, a long press on tabs offers a
/// new tab, a new private tab, closing this tab and bringing back a closed one.
struct PhoneToolbar: View {
    @Environment(\.sid) private var sid
    @Environment(\.chromeRoom) private var room
    let canGoBack: Bool
    let canGoForward: Bool
    let tabCount: Int
    let canReopen: () -> Bool
    let history: () -> [HistoryStop]
    let onBack: () -> Void
    let onForward: () -> Void
    let onNewTab: () -> Void
    let onTabs: () -> Void
    let onMenu: () -> Void
    let onGoTo: (Int) -> Void
    let onNoHistory: () -> Void
    let onNewPrivateTab: () -> Void
    let onCloseTab: () -> Void
    let onReopenTab: () -> Void
    @State private var backMenu = false
    @State private var stops: [HistoryStop] = []
    @State private var tabsMenu = false
    @State private var reopenable = false

    var body: some View {
        if SidGlassSystem.isLiquid {
            // iOS 26: the five buttons float on a capsule of Liquid Glass over the page
            row
                .padding(.horizontal, 6)
                .sidGlass(Capsule(), fallback: .clear, tint: sid.chrome.opacity(0.3), interactive: false)
                .padding(.horizontal, 12)
                .padding(.top, 2)
                .padding(.bottom, room + 6)
        } else {
            row
                .padding(.horizontal, 6)
                .padding(.bottom, room)
        }
    }

    private var row: some View {
        HStack(spacing: 0) {
            ToolButton(
                description: t("browser_back"), dimmed: !canGoBack, onClick: onBack, longClickLabel: t("chrome_back_history"),
                onLongClick: {
                    stops = history()
                    if stops.isEmpty { onNoHistory() } else { backMenu = true }
                }
            ) { SidIcon("back") }
            .chromePopover(isPresented: $backMenu) {
                BackHistoryMenu(stops: stops, onDismiss: { backMenu = false }, onGoTo: onGoTo)
            }
            ToolButton(description: t("browser_forward"), dimmed: !canGoForward, onClick: onForward) { SidIcon("fwd") }
            ToolButton(description: t("common_new_tab"), dimmed: false, onClick: onNewTab) { SidIcon("plus") }
            ToolButton(
                description: tplural("browser_tabs_button", tabCount), dimmed: false, onClick: onTabs,
                longClickLabel: t("ios_chrome_tabs_menu"),
                onLongClick: {
                    reopenable = canReopen()
                    tabsMenu = true
                }
            ) { TabBox(count: tabCount) }
            .chromePopover(isPresented: $tabsMenu) {
                TabsMenu(
                    reopenable: reopenable, onDismiss: { tabsMenu = false }, onNewTab: onNewTab,
                    onNewPrivateTab: onNewPrivateTab, onCloseTab: onCloseTab, onReopenTab: onReopenTab)
            }
            ToolButton(description: t("browser_menu"), dimmed: false, onClick: onMenu) { SidIcon("dots") }
        }
    }
}
