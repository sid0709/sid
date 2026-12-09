import SwiftUI
import UIKit

/// What is moving the page sideways.
enum SwipeKind { case none, tabs }

/// The page following a finger along the address pill to the next or previous tab (past the last one it is a new tab). The
/// edges of the screen are WebKit's own swipe for back and forward. The Android app has the same (`SwipeState`).
@MainActor
final class SwipeState: ObservableObject {
    /// How far the page is moved, in points; negative is to the left.
    @Published private(set) var x: CGFloat = 0
    @Published private(set) var kind = SwipeKind.none
    /// The width of the page area, set by the layer that draws it.
    var width: CGFloat = 1
    /// Whether the page is settling after a touch, and how many times a touch has cut a settle short: a settle that a new
    /// touch has cut short must not put the page back under the finger.
    private var settling = false
    private var interruptions = 0

    /// The finger is `dx` from where it touched. Past the first tab, a swipe to the right only stretches a little.
    func dragTabs(_ dx: CGFloat, hasPrevious: Bool) {
        let moved = dx < 0 || hasPrevious ? dx : min(40, dx * 0.25)
        var now = Transaction()
        now.disablesAnimations = true
        withTransaction(now) {
            if settling {
                settling = false
                interruptions += 1
            }
            kind = .tabs
            x = min(max(moved, -width), width)
        }
    }

    /// The finger let go. The page settles on the neighbour (calling `go` with whether it is the next tab) when it was
    /// dragged past 30 % of the width or flicked, else it goes back.
    func endTabs(dx: CGFloat, velocity: CGFloat, cancelled: Bool, hasPrevious: Bool, go: @escaping (_ toNext: Bool) -> Void) {
        let towardNext = dx < 0
        let possible = towardNext || hasPrevious
        let fast = abs(velocity) > 600 && (velocity < 0) == (dx < 0)
        let leave = !cancelled && possible && (abs(dx) > width * 0.3 || fast)
        let target = leave ? (towardNext ? -width : width) : 0
        let mine = interruptions
        settling = true
        withAnimation(.chromeEase(0.3), completionCriteria: .logicallyComplete) {
            x = target
        } completion: { [self] in
            if leave {
                UIImpactFeedbackGenerator(style: .light).impactOccurred()
                go(towardNext)
            }
            guard mine == interruptions else { return }
            settling = false
            var now = Transaction()
            now.disablesAnimations = true
            withTransaction(now) {
                x = 0
                kind = .none
            }
        }
    }
}

extension BrowserStore {
    /// The tab before and after the one in front, in the set that is showing.
    var previousTab: MobileTab? {
        guard let index = activeIndex, index > 0 else { return nil }
        return state.tabs[index - 1]
    }

    var nextTab: MobileTab? {
        guard let index = activeIndex, index + 1 < state.tabs.count else { return nil }
        return state.tabs[index + 1]
    }

    private var activeIndex: Int? {
        state.tabs.firstIndex { $0.id == state.active?.id }
    }
}

/// The page, moved by `swipe`; beside it the tab it is moving to.
struct SwipeLayer<Page: View>: View {
    @EnvironmentObject private var store: BrowserStore
    @ObservedObject var swipe: SwipeState
    let page: Page

    var body: some View {
        ZStack {
            if swipe.kind == .tabs && swipe.x != 0 { neighbour }
            page.offset(x: swipe.x)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .clipped()
        .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { swipe.width = max(1, $0) }
    }

    @ViewBuilder
    private var neighbour: some View {
        let ahead = swipe.x < 0
        let tab = ahead ? store.nextTab : store.previousTab
        NeighborPage(tab: tab, preview: tab.flatMap { store.previews[$0.id] }, showNew: ahead && tab == nil)
            .offset(x: swipe.x + (ahead ? swipe.width : -swipe.width))
    }
}

/// The tab on the other side, as the design shows its page: a new tab page where a tab is new or empty, else its small
/// picture, else its name.
private struct NeighborPage: View {
    @EnvironmentObject private var store: BrowserStore
    @Environment(\.sid) private var sid
    let tab: MobileTab?
    let preview: UIImage?
    let showNew: Bool

    var body: some View {
        ZStack {
            sid.bg
            if showNew {
                NewTabPage(isPrivate: store.state.privateMode, onSearch: {}).allowsHitTesting(false)
            } else if let tab, tab.isStartPage && !tab.loading {
                NewTabPage(isPrivate: tab.private, onSearch: {}).allowsHitTesting(false)
            } else if let preview {
                Image(uiImage: preview)
                    .resizable()
                    .scaledToFill()
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
                    .clipped()
            } else if let tab {
                ChromeText(tabLabel(tab), 18, weight: 620, maxLines: 2, align: .center)
                    .padding(.horizontal, 32)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .clipped()
        .accessibilityHidden(true)
    }
}
