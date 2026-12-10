import SwiftUI
import UIKit

// The finger on a card, along the way that closes it. From iOS 18 it is a UIKit pan, as the system's own swipe to delete
// is: it begins only when the finger sets off the way that closes the card, and the scroll view around the cards waits
// for it to give up first. So a card follows a swipe from its first point, and the cards still scroll (or page, in the
// carousel) when the finger goes the other way. A SwiftUI drag inside a scroll view cannot do both there: it either holds
// the scroll view still (the carousel did not page, the stack did not scroll) or is taken over by it halfway (a grid card
// snapped back in the middle of a swipe). On iOS 17 it stays a SwiftUI drag, which stops the scrolling while it has the card.

extension View {
    /// Lets a finger move a card along `axis` (sideways; or, `.vertical`, up): `moved` is told how far the card is from rest
    /// (pt; negative: left, or up), `ended` the finger's speed as it lets go (pt a second, the same way), `cancelled` that
    /// the drag was taken from the card. `swiping` asks the layout to stop scrolling meanwhile (iOS 17 only).
    func cardDrag(
        enabled: Bool, axis: Axis, swiping: @escaping (Bool) -> Void, moved: @escaping (CGFloat) -> Void,
        ended: @escaping (CGFloat) -> Void, cancelled: @escaping () -> Void
    ) -> some View {
        modifier(CardDrag(enabled: enabled, axis: axis, swiping: swiping, moved: moved, ended: ended, cancelled: cancelled))
    }
}

private struct CardDrag: ViewModifier {
    let enabled: Bool
    let axis: Axis
    let swiping: (Bool) -> Void
    let moved: (CGFloat) -> Void
    let ended: (CGFloat) -> Void
    let cancelled: () -> Void

    func body(content: Content) -> some View {
        if !enabled {
            content
        } else if #available(iOS 18.0, *) {
            content.gesture(CardPan(axis: axis, moved: moved, ended: ended, cancelled: cancelled))
        } else {
            content.modifier(CardSwiftUIDrag(axis: axis, swiping: swiping, moved: moved, ended: ended, cancelled: cancelled))
        }
    }
}

/// The card's UIKit pan (iOS 18 and later).
@available(iOS 18.0, *)
private struct CardPan: UIGestureRecognizerRepresentable {
    let axis: Axis
    let moved: (CGFloat) -> Void
    let ended: (CGFloat) -> Void
    let cancelled: () -> Void

    func makeCoordinator(converter: CoordinateSpaceConverter) -> CardPanDelegate {
        CardPanDelegate()
    }

    func makeUIGestureRecognizer(context: Context) -> UIPanGestureRecognizer {
        let pan = UIPanGestureRecognizer()
        pan.maximumNumberOfTouches = 1
        pan.delegate = context.coordinator
        context.coordinator.axis = axis
        return pan
    }

    func updateUIGestureRecognizer(_ recognizer: UIPanGestureRecognizer, context: Context) {
        context.coordinator.axis = axis
    }

    func handleUIGestureRecognizerAction(_ recognizer: UIPanGestureRecognizer, context: Context) {
        let delegate = context.coordinator
        switch recognizer.state {
        case .began:
            // The card sets off from where the pan began: the few points the finger went before are not made up at once.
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
        axis == .horizontal ? point.x : point.y
    }
}

/// Lets a card's pan begin only the way that closes the card, and has the scroll views around the card wait for it to give
/// up before they scroll.
@MainActor
private final class CardPanDelegate: NSObject, UIGestureRecognizerDelegate {
    var axis = Axis.horizontal
    /// How far the finger had gone, along the way, when the pan began.
    var start: CGFloat = 0

    func gestureRecognizerShouldBegin(_ gestureRecognizer: UIGestureRecognizer) -> Bool {
        guard let pan = gestureRecognizer as? UIPanGestureRecognizer else { return true }
        let way = pan.translation(in: nil)
        switch axis {
        case .horizontal: return abs(way.x) > abs(way.y) * 1.15
        case .vertical: return way.y < 0 && abs(way.y) > abs(way.x) * 1.15
        }
    }

    func gestureRecognizer(
        _ gestureRecognizer: UIGestureRecognizer, shouldBeRequiredToFailBy otherGestureRecognizer: UIGestureRecognizer
    ) -> Bool {
        otherGestureRecognizer is UIPanGestureRecognizer && otherGestureRecognizer.view is UIScrollView
    }
}

/// The card's SwiftUI drag (iOS 17): whether a drag is the card's is decided once, as it sets off (the design's `axis`);
/// one that is not is left to the scrolling around the card.
private struct CardSwiftUIDrag: ViewModifier {
    let axis: Axis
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
            let card = axis == .horizontal
                ? abs(across) > abs(along) * 1.15
                : along < 0 && abs(along) > abs(across) * 1.15
            mine = card
            if card { swiping(true) }
        }
        guard mine == true else { return }
        let way = axis == .horizontal ? across : along
        // Without the slop, so that the card sets off from where the slop was crossed.
        moved(way > 0 ? max(0, way - slop) : min(0, way + slop))
    }

    private func finished(_ drag: DragGesture.Value) {
        defer { mine = nil }
        guard mine == true else { return }
        swiping(false)
        ended(axis == .horizontal ? drag.velocity.width : drag.velocity.height)
    }
}
