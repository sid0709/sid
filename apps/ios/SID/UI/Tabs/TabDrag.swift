import SwiftUI
import UIKit

// A finger moving a card, or the stack's deck, one way. From iOS 18 it is a UIKit pan, as the system's own swipe to delete
// is: it begins only when the finger sets off its way, and the scroll view around the cards waits for it to give up
// first. So a card follows a swipe from its first point, and the cards still scroll (or page, in the carousel) when the
// finger goes another way; the deck and its cards' sideways swipes share a finger the same way. A SwiftUI drag inside a
// scroll view cannot do both there: it either holds the scroll view still (the carousel did not page, the stack did not
// scroll) or is taken over by it halfway (a grid card snapped back in the middle of a swipe). On iOS 17 it stays a SwiftUI
// drag, which stops the scrolling while it has the card.

/// The way a finger moves what it holds.
enum TabDragWay {
    /// Sideways: a card that closes so.
    case sideways
    /// Up: a card that closes so, in the carousel (which pages sideways).
    case up
    /// Up and down: the stack's deck.
    case vertical
}

extension View {
    /// Lets a finger move what this is the way `way`: `moved` is told how far it has gone since it took hold (pt; negative:
    /// left, or up), `ended` the finger's speed as it lets go (pt a second, the same way), `cancelled` that the hold was
    /// taken away. `swiping` asks the layout to stop scrolling meanwhile (iOS 17 only).
    func tabDrag(
        enabled: Bool, way: TabDragWay, swiping: @escaping (Bool) -> Void, moved: @escaping (CGFloat) -> Void,
        ended: @escaping (CGFloat) -> Void, cancelled: @escaping () -> Void
    ) -> some View {
        modifier(TabDrag(enabled: enabled, way: way, swiping: swiping, moved: moved, ended: ended, cancelled: cancelled))
    }
}

private struct TabDrag: ViewModifier {
    let enabled: Bool
    let way: TabDragWay
    let swiping: (Bool) -> Void
    let moved: (CGFloat) -> Void
    let ended: (CGFloat) -> Void
    let cancelled: () -> Void

    func body(content: Content) -> some View {
        if !enabled {
            content
        } else if #available(iOS 18.0, *) {
            content.gesture(TabPan(way: way, moved: moved, ended: ended, cancelled: cancelled))
        } else {
            content.modifier(TabSwiftUIDrag(way: way, swiping: swiping, moved: moved, ended: ended, cancelled: cancelled))
        }
    }
}

/// The UIKit pan (iOS 18 and later).
@available(iOS 18.0, *)
private struct TabPan: UIGestureRecognizerRepresentable {
    let way: TabDragWay
    let moved: (CGFloat) -> Void
    let ended: (CGFloat) -> Void
    let cancelled: () -> Void

    func makeCoordinator(converter: CoordinateSpaceConverter) -> TabPanDelegate {
        TabPanDelegate()
    }

    func makeUIGestureRecognizer(context: Context) -> UIPanGestureRecognizer {
        let pan = UIPanGestureRecognizer()
        pan.maximumNumberOfTouches = 1
        pan.delegate = context.coordinator
        context.coordinator.way = way
        return pan
    }

    func updateUIGestureRecognizer(_ recognizer: UIPanGestureRecognizer, context: Context) {
        context.coordinator.way = way
    }

    func handleUIGestureRecognizerAction(_ recognizer: UIPanGestureRecognizer, context: Context) {
        let delegate = context.coordinator
        switch recognizer.state {
        case .began:
            // It sets off from where the pan began: the few points the finger went before are not made up at once.
            delegate.start = along(recognizer.translation(in: nil))
            moved(0)
        case .changed:
            moved(along(recognizer.translation(in: nil)) - delegate.start)
        case .ended:
            ended(along(recognizer.velocity(in: nil)))
        case .cancelled, .failed:
            cancelled()
        default:
            break
        }
    }

    private func along(_ point: CGPoint) -> CGFloat {
        way == .sideways ? point.x : point.y
    }
}

/// Lets a pan begin only its own way, and has the scroll views around it wait for it to give up before they scroll.
@MainActor
private final class TabPanDelegate: NSObject, UIGestureRecognizerDelegate {
    var way = TabDragWay.sideways
    /// How far the finger had gone, along the way, when the pan began.
    var start: CGFloat = 0

    func gestureRecognizerShouldBegin(_ gestureRecognizer: UIGestureRecognizer) -> Bool {
        guard let pan = gestureRecognizer as? UIPanGestureRecognizer else { return true }
        let went = pan.translation(in: nil)
        switch way {
        case .sideways: return abs(went.x) > abs(went.y) * 1.15
        case .up: return went.y < 0 && abs(went.y) > abs(went.x) * 1.15
        case .vertical: return abs(went.y) > abs(went.x)
        }
    }

    func gestureRecognizer(
        _ gestureRecognizer: UIGestureRecognizer, shouldBeRequiredToFailBy otherGestureRecognizer: UIGestureRecognizer
    ) -> Bool {
        otherGestureRecognizer is UIPanGestureRecognizer && otherGestureRecognizer.view is UIScrollView
    }
}

/// The SwiftUI drag (iOS 17): whether a drag is this one's is decided once, as it sets off (the design's `axis`); one that
/// is not is left to the scrolling around it.
private struct TabSwiftUIDrag: ViewModifier {
    let way: TabDragWay
    let swiping: (Bool) -> Void
    let moved: (CGFloat) -> Void
    let ended: (CGFloat) -> Void
    let cancelled: () -> Void
    @State private var mine: Bool?
    @GestureState private var live = false

    /// How far a finger goes before it is a drag (the design's `slop`).
    private let slop: CGFloat = 9

    func body(content: Content) -> some View {
        content
            .simultaneousGesture(
                DragGesture(minimumDistance: slop)
                    .updating($live) { _, state, _ in state = true }
                    .onChanged(changed)
                    .onEnded(finished)
            )
            // The drag was taken away without ending (the scroll view took it, or the touch was cancelled).
            .onChange(of: live) { _, now in
                guard !now else { return }
                if mine == true {
                    swiping(false)
                    cancelled()
                }
                mine = nil
            }
    }

    private func changed(_ drag: DragGesture.Value) {
        let across = drag.translation.width
        let along = drag.translation.height
        if mine == nil {
            let taken: Bool
            switch way {
            case .sideways: taken = abs(across) > abs(along) * 1.15
            case .up: taken = along < 0 && abs(along) > abs(across) * 1.15
            case .vertical: taken = abs(along) > abs(across)
            }
            mine = taken
            if taken { swiping(true) }
        }
        guard mine == true else { return }
        let went = way == .sideways ? across : along
        // Without the slop, so that it sets off from where the slop was crossed.
        moved(went > 0 ? max(0, went - slop) : min(0, went + slop))
    }

    private func finished(_ drag: DragGesture.Value) {
        defer { mine = nil }
        guard mine == true else { return }
        swiping(false)
        ended(way == .sideways ? drag.velocity.width : drag.velocity.height)
    }
}
