import SwiftUI
import UIKit

/// What the closed address pill's touches turn into: a tap opens it for typing, a long press offers the address menu, a
/// swipe sideways moves between tabs (the page follows the finger), a swipe up opens the tab switcher.
struct PillGestureHandlers {
    let onTap: () -> Void
    let onLongPress: () -> Void
    let onSideways: (_ dx: CGFloat) -> Void
    /// `velocity` is points a second along x; `cancelled` is a touch the system took away.
    let onSidewaysEnd: (_ dx: CGFloat, _ velocity: CGFloat, _ cancelled: Bool) -> Void
    let onUp: () -> Void
}

/// Where a touch on the pill has got to.
private enum PillTouch { case idle, pending, longPressed, sideways, up, ignored }

/// A recent position of the finger, to tell how fast it was going when it let go.
private struct FingerSample {
    let time: TimeInterval
    let point: CGPoint
}

private struct PillGestureModifier: ViewModifier {
    let handlers: PillGestureHandlers
    @State private var touch = PillTouch.idle
    @State private var timer: Task<Void, Never>?
    @State private var samples: [FingerSample] = []
    @GestureState private var down = false

    /// How long a touch stays still before it is a long press, and how far it may wander and still be a tap (the design's
    /// `lpMs` and `slop` for the pill).
    private static let longPress: Duration = .milliseconds(520)
    private static let slop: CGFloat = 8
    /// A swipe up that goes this far, or this fast (points, points a second), opens the tab switcher.
    private static let upDistance: CGFloat = 38
    private static let upSpeed: CGFloat = 450

    func body(content: Content) -> some View {
        content
            .contentShape(Rectangle())
            .gesture(
                DragGesture(minimumDistance: 0)
                    .updating($down) { _, state, _ in state = true }
                    .onChanged(changed)
                    .onEnded(ended)
            )
            // A touch that the system takes away ends without `onEnded`: the page must not stay where the finger left it.
            .onChange(of: down) { _, isDown in
                if !isDown { lost() }
            }
    }

    private func changed(_ value: DragGesture.Value) {
        switch touch {
        case .idle:
            touch = .pending
            samples = [FingerSample(time: value.time.timeIntervalSinceReferenceDate, point: value.location)]
            timer = Task { @MainActor in
                try? await Task.sleep(for: Self.longPress)
                guard !Task.isCancelled, touch == .pending else { return }
                touch = .longPressed
                UIImpactFeedbackGenerator(style: .medium).impactOccurred()
                handlers.onLongPress()
            }
        case .pending:
            track(value)
            let moved = value.translation
            guard hypot(moved.width, moved.height) > Self.slop else { return }
            timer?.cancel()
            let horizontal = abs(moved.width) > abs(moved.height)
            if !horizontal && moved.height >= 0 {
                touch = .ignored
            } else if horizontal {
                touch = .sideways
                handlers.onSideways(moved.width)
            } else {
                touch = .up
            }
        case .sideways:
            track(value)
            handlers.onSideways(value.translation.width)
        case .up:
            track(value)
        case .longPressed, .ignored:
            break
        }
    }

    private func ended(_ value: DragGesture.Value) {
        timer?.cancel()
        track(value)
        let velocity = fingerVelocity()
        let dx = value.translation.width
        let dy = value.translation.height
        let was = touch
        touch = .idle
        samples = []
        switch was {
        case .pending:
            handlers.onTap()
        case .sideways:
            handlers.onSidewaysEnd(dx, velocity.x, false)
        case .up:
            if dy < -Self.upDistance || velocity.y < -Self.upSpeed {
                UIImpactFeedbackGenerator(style: .light).impactOccurred()
                handlers.onUp()
            }
        case .idle, .longPressed, .ignored:
            break
        }
    }

    private func lost() {
        guard touch != .idle else { return }
        timer?.cancel()
        let was = touch
        touch = .idle
        samples = []
        if was == .sideways { handlers.onSidewaysEnd(0, 0, true) }
    }

    private func track(_ value: DragGesture.Value) {
        samples.append(FingerSample(time: value.time.timeIntervalSinceReferenceDate, point: value.location))
        if samples.count > 12 { samples.removeFirst(samples.count - 12) }
    }

    /// Points a second over the last tenth of a second of the touch.
    private func fingerVelocity() -> CGPoint {
        guard let last = samples.last,
              let first = samples.first(where: { last.time - $0.time <= 0.1 }),
              last.time > first.time else { return .zero }
        let span = CGFloat(last.time - first.time)
        return CGPoint(x: (last.point.x - first.point.x) / span, y: (last.point.y - first.point.y) / span)
    }
}

extension View {
    /// Gives this view the gestures of the closed address pill.
    func pillGestures(_ handlers: PillGestureHandlers) -> some View {
        modifier(PillGestureModifier(handlers: handlers))
    }
}
