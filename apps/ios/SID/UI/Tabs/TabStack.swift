import SwiftUI
import UIKit

// The tabs as a deck (the "Stack" way of showing them): one card in focus, whole, with the title rows of the cards before
// it above and of the next ones below. A swipe up slides the next card up over it, following the finger, and that card
// comes into focus; a swipe down slides the card in focus away, down, and the one before comes into focus. Let go, the
// deck settles on a card on a spring that keeps the finger's speed (a flick passes several), and each card that comes into
// focus ticks, as the carousel's do. It opens with the tab in front in focus. A tap on a card opens its tab, a swipe
// sideways closes it.

/// The deck's sizes, and where each card lies for a focus.
struct StackMetrics {
    /// How much taller than wide a card's picture is.
    static let ratio: CGFloat = 0.95
    /// The title row of a card that shows when another lies over it.
    static let peek: CGFloat = 56
    /// The room over the deck, and between the card in focus and the next.
    static let top: CGFloat = 12
    static let gap: CGFloat = 12

    let cardWidth: CGFloat
    let cardHeight: CGFloat
    /// How many title rows show above the card in focus: as many as fit with the next card's row below it.
    let above: CGFloat
    let count: Int

    @MainActor
    init(size: CGSize, count: Int) {
        cardWidth = max(1, size.width - 28)
        cardHeight = 40 + cardWidth * Self.ratio
        let room = size.height - (SwitcherFootMetrics.height + 34) - Self.top - cardHeight - Self.gap - Self.peek * 0.6
        above = CGFloat(min(3, max(0, Int(room / Self.peek))))
        self.count = count
    }

    /// The last card's place.
    var last: CGFloat { CGFloat(max(0, count - 1)) }

    /// Where the top of card `index` lies when the focus is `focus` (a card's place, counted from the first; between two
    /// while the deck moves): the cards before it as rows above it, the oldest under the top one; the next card below it,
    /// and the rest as rows under that.
    func top(of index: Int, focus: CGFloat) -> CGFloat {
        let x = CGFloat(index) - focus
        let base = Self.top + min(above, focus) * Self.peek
        if x >= 1 { return base + cardHeight + Self.gap + (x - 1) * Self.peek }
        if x >= 0 { return base + x * (cardHeight + Self.gap) }
        return base + max(x, -above) * Self.peek
    }

    /// How far the card coming into focus moves for a whole card of focus: what makes it follow the finger exactly.
    func travel(at focus: CGFloat) -> CGFloat {
        cardHeight + Self.gap - (focus < above ? Self.peek : 0)
    }
}

struct TabStack: View {
    @Environment(\.accessibilityReduceMotion) private var calm
    let input: TabLayoutInput
    @State private var deck: StackDeck

    init(input: TabLayoutInput) {
        self.input = input
        let index = input.tabs.firstIndex { $0.id == input.activeId } ?? max(0, input.tabs.count - 1)
        _deck = State(initialValue: StackDeck(focus: CGFloat(index)))
    }

    var body: some View {
        let metrics = StackMetrics(size: input.size, count: input.tabs.count)
        ZStack(alignment: .top) {
            ForEach(Array(input.tabs.enumerated()), id: \.element.id) { index, tab in
                input.card(tab, ratio: StackMetrics.ratio)
                    .frame(width: metrics.cardWidth)
                    .modifier(StackPlace(index: index, deck: deck, metrics: metrics, calm: calm))
                    .zIndex(Double(index))
                    .transition(.tabCard)
            }
        }
        .frame(width: input.size.width, height: input.size.height, alignment: .top)
        .contentShape(Rectangle())
        .tabDrag(
            enabled: true, way: .vertical, swiping: { _ in }, moved: { deck.drag($0, metrics) },
            ended: { deck.release($0, metrics) }, cancelled: { deck.cancel(metrics) })
        .animation(.tabReflow, value: input.tabs.map(\.id))
        .onChange(of: input.tabs.map(\.id)) { old, new in deck.tabsChanged(from: old, to: new, active: input.activeId) }
        .onDisappear { deck.stop() }
        .accessibilityScrollAction { edge in
            switch edge {
            case .bottom: deck.page(1, metrics)
            case .top: deck.page(-1, metrics)
            default: break
            }
        }
    }
}

/// Puts a card where the deck's focus has it. The only part of the deck that reads the focus, so that a move redraws
/// no card. The cards before the one in focus lie a little deeper, each a little smaller; past the rows that show, they
/// fade under the top one.
private struct StackPlace: ViewModifier {
    let index: Int
    let deck: StackDeck
    let metrics: StackMetrics
    let calm: Bool

    func body(content: Content) -> some View {
        let focus = deck.focus
        let x = CGFloat(index) - focus
        let depth = calm ? 0 : min(max(-x, 0), metrics.above + 1)
        let under = x < -metrics.above ? min(1, -metrics.above - x) : 0
        content
            .scaleEffect(1 - depth * 0.03, anchor: .top)
            .opacity(1 - under)
            .offset(y: metrics.top(of: index, focus: focus))
    }
}

@MainActor private let deckTick = UISelectionFeedbackGenerator()

/// The deck's focus: moved by the finger, then settled on a spring frame by frame, so that a finger can catch the deck
/// anywhere on its way and each card it passes ticks.
@MainActor
@Observable
final class StackDeck {
    /// The card in focus, counted from the first; between two while the deck moves.
    var focus: CGFloat

    @ObservationIgnored private var holding = false
    @ObservationIgnored private var lastOffset: CGFloat = 0
    @ObservationIgnored private var ticked: Int
    @ObservationIgnored private var count = 0
    @ObservationIgnored private var link: CADisplayLink?
    @ObservationIgnored private var run = Run()

    /// A settling: from where, to which card, at what speed (cards a second), since when, for how long.
    private struct Run {
        var from: CGFloat = 0
        var to: CGFloat = 0
        var velocity: CGFloat = 0
        var start: CFTimeInterval = 0
        var duration: TimeInterval = 0
    }

    private static let spring = Spring(duration: 0.42, bounce: 0)

    init(focus: CGFloat) {
        self.focus = focus
        ticked = Int(focus.rounded())
    }

    /// The finger has moved the deck `offset` pt (down: positive) since it took hold.
    func drag(_ offset: CGFloat, _ metrics: StackMetrics) {
        count = metrics.count
        guard holding else {
            // Taken hold of, wherever it was on its way.
            holding = true
            stop()
            lastOffset = offset
            return
        }
        var step = -(offset - lastOffset) / metrics.travel(at: focus)
        lastOffset = offset
        // Past either end it holds back.
        if focus < 0 || focus > metrics.last { step *= 0.3 }
        focus += step
        tickIfMoved()
    }

    /// The finger let go at `speed` pt a second (down: positive): the deck settles on the card that speed takes it to, or
    /// at least the next one the finger was flicking toward.
    func release(_ speed: CGFloat, _ metrics: StackMetrics) {
        holding = false
        let velocity = -speed / metrics.travel(at: focus)
        var target = (focus + velocity * 0.16).rounded()
        if abs(speed) > 300, target == focus.rounded() { target += velocity > 0 ? 1 : -1 }
        settle(to: min(max(target, 0), metrics.last), velocity: velocity, metrics)
    }

    /// The hold was taken away: the deck settles on the nearest card.
    func cancel(_ metrics: StackMetrics) {
        holding = false
        settle(to: min(max(focus.rounded(), 0), metrics.last), velocity: 0, metrics)
    }

    /// One card on or back (VoiceOver's scrolling).
    func page(_ by: Int, _ metrics: StackMetrics) {
        settle(to: min(max(focus.rounded() + CGFloat(by), 0), metrics.last), velocity: 0, metrics)
    }

    /// The cards changed: the card in focus stays in focus while it is there; else the one now in its place takes it (or
    /// the tab in front, when the whole set changed).
    func tabsChanged(from old: [UInt64], to new: [UInt64], active: UInt64?) {
        stop()
        holding = false
        count = new.count
        guard !new.isEmpty else { return }
        let index = Int(min(max(focus.rounded(), 0), CGFloat(max(0, old.count - 1))))
        let target: Int
        if old.indices.contains(index), let kept = new.firstIndex(of: old[index]) {
            target = kept
        } else if !new.contains(where: old.contains) {
            target = active.flatMap { new.firstIndex(of: $0) } ?? new.count - 1
        } else {
            target = min(index, new.count - 1)
        }
        ticked = target
        withAnimation(.tabReflow) { focus = CGFloat(target) }
    }

    /// Stops the settling where it is.
    func stop() {
        link?.invalidate()
        link = nil
    }

    private func settle(to target: CGFloat, velocity: CGFloat, _ metrics: StackMetrics) {
        stop()
        count = metrics.count
        let way = target - focus
        run = Run(
            from: focus, to: target, velocity: velocity, start: CACurrentMediaTime(),
            duration: Self.spring.settlingDuration(target: way, initialVelocity: velocity, epsilon: 0.001))
        let link = CADisplayLink(target: StackDeckFrames(deck: self), selector: #selector(StackDeckFrames.frame(_:)))
        link.add(to: .main, forMode: .common)
        self.link = link
    }

    /// One frame of the settling.
    fileprivate func frame() {
        let time = CACurrentMediaTime() - run.start
        if time >= run.duration {
            focus = run.to
            stop()
        } else {
            focus = run.from + Self.spring.value(target: run.to - run.from, initialVelocity: run.velocity, time: time)
        }
        tickIfMoved()
    }

    /// A tick for each card that comes into focus (none past the ends).
    private func tickIfMoved() {
        let now = Int(min(max(focus, 0), CGFloat(max(0, count - 1))).rounded())
        guard now != ticked else { return }
        ticked = now
        if ChromePrefs.shared.haptics { deckTick.selectionChanged() }
    }
}

/// What the screen's frames call while the deck settles: it holds the deck weakly, and stops the frames once it is gone.
@MainActor
private final class StackDeckFrames: NSObject {
    weak var deck: StackDeck?

    init(deck: StackDeck) {
        self.deck = deck
    }

    @objc func frame(_ link: CADisplayLink) {
        guard let deck else {
            link.invalidate()
            return
        }
        deck.frame()
    }
}
