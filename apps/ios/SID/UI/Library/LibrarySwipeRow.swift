import SwiftUI

private enum SwipeMetrics {
    /// How far a row must be pulled to count as thrown away, in pt (the design's 110 px).
    static let distance: CGFloat = 110
    /// How quick a flick must be to throw a row away, in pt per second (the design's 0.6 px per ms).
    static let speed: CGFloat = 600
    /// How long to wait, once a row is thrown, for the list to drop it before taking it back.
    static let dropWait = Duration.milliseconds(150)
}

/// A row that is thrown away by pulling it to the left (the design's `.li-wrap` and `.li-act`): a red strip with a bin
/// shows under it. Pulled far enough or flicked, it slides out, shrinks to nothing and `onThrown` is called; let go
/// sooner and it springs back. `identity` says which row this is, so a row that takes over this place in the list does
/// not start out thrown. With `enabled` false it stays where it is.
struct LibrarySwipeRow<Content: View>: View {
    let identity: AnyHashable
    let enabled: Bool
    let onThrown: () -> Void
    let content: Content

    init(identity: AnyHashable, enabled: Bool = true, onThrown: @escaping () -> Void, @ViewBuilder content: () -> Content) {
        self.identity = identity
        self.enabled = enabled
        self.onThrown = onThrown
        self.content = content()
    }

    var body: some View {
        SwipeBody(enabled: enabled, onThrown: onThrown, content: content)
            .id(identity)
    }
}

/// Keeps the share `kept` (0 to 1) of its child's height, so a row can shrink away while the rows under it move up.
private struct KeptLayout: Layout {
    var kept: CGFloat

    var animatableData: CGFloat {
        get { kept }
        set { kept = newValue }
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let size = subviews.first?.sizeThatFits(ProposedViewSize(width: proposal.width, height: nil)) ?? .zero
        return CGSize(width: size.width, height: size.height * kept)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        subviews.first?.place(
            at: bounds.origin, anchor: .topLeading, proposal: ProposedViewSize(width: bounds.width, height: nil)
        )
    }
}

private struct SwipeBody<Content: View>: View {
    @Environment(\.sid) private var sid
    let enabled: Bool
    let onThrown: () -> Void
    let content: Content
    /// How far the row is pulled to the left, 0 or less.
    @State private var slide: CGFloat = 0
    /// The share of its height the row still takes: it is 0 once it is thrown.
    @State private var kept: CGFloat = 1
    @State private var width: CGFloat = 0
    /// Whether the touch that is down is a pull to the left; nil until it has moved far enough to tell.
    @State private var pulling: Bool?
    /// Whether the row is on its way out or back, so a finger put down meanwhile does not start another one.
    @State private var settling = false
    @GestureState private var touching = false

    var body: some View {
        KeptLayout(kept: kept) {
            content
                .offset(x: slide)
                .background(alignment: .trailing) { strip }
        }
        .clipped()
        .onGeometryChange(for: CGFloat.self, of: { $0.size.width }) { width = $0 }
        .simultaneousGesture(drag)
        .onChange(of: touching) { _, down in
            // A touch that ended without a lift (a system gesture took it) leaves the row where it is: bring it back.
            guard !down else { return }
            pulling = nil
            if !settling && slide != 0 { settle(far: false) }
        }
    }

    /// The red strip with the bin that the row slides off.
    private var strip: some View {
        ZStack {
            sid.danger
            SidIcon("trash", size: 22, tint: sid.paper)
        }
        .frame(width: 100)
        .opacity(slide < 0 ? 1 : 0)
    }

    private var drag: some Gesture {
        DragGesture(minimumDistance: 9)
            .updating($touching) { _, state, _ in state = true }
            .onChanged { value in
                guard enabled, !settling else { return }
                if pulling == nil {
                    // Only a pull to the left that is clearly more across than up or down moves the row.
                    pulling = value.translation.width < 0 && abs(value.translation.width) > abs(value.translation.height) * 1.2
                }
                if pulling == true { slide = min(0, value.translation.width) }
            }
            .onEnded { value in
                let wasPulling = pulling == true
                pulling = nil
                guard enabled, wasPulling, !settling else { return }
                settle(far: -slide > SwipeMetrics.distance || value.velocity.width < -SwipeMetrics.speed)
            }
    }

    private func settle(far: Bool) {
        settling = true
        guard far else {
            withAnimation(.libSpring(0.28), completionCriteria: .logicallyComplete) {
                slide = 0
            } completion: {
                settling = false
            }
            return
        }
        withAnimation(.libEase(0.2), completionCriteria: .logicallyComplete) {
            slide = -width
        } completion: {
            withAnimation(.libEase(0.2), completionCriteria: .logicallyComplete) {
                kept = 0
            } completion: {
                onThrown()
                Task { @MainActor in await takeBack() }
            }
        }
    }

    /// A row the list dropped leaves the screen, and this wait with it. One still here was not removed: it comes back.
    private func takeBack() async {
        try? await Task.sleep(for: SwipeMetrics.dropWait)
        var transaction = Transaction()
        transaction.disablesAnimations = true
        withTransaction(transaction) {
            slide = 0
            kept = 1
        }
        settling = false
    }
}
