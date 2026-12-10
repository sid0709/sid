import SwiftUI
import UIKit

/// Sid's pull-to-refresh, drawn in the page's `UIRefreshControl` in place of the system spinner. The control still does
/// the work (the pull, and the room it holds open while the page loads); its own spinner is hidden by a clear tint.
///
/// The Sid mark is two halves, each the other turned half a turn. As the page is pulled, the halves sweep in from apart
/// and turned back, and close on each other. When the release reloads, they lock with a pop and a tap of the Taptic
/// Engine, then turn half a turn a beat, parting a little and closing again at each beat. The mark is the same after half
/// a turn, so the turning has no seam, and it stops at the end of a beat, whole and upright, before it sinks back into the
/// page. With Reduce Motion the mark only breathes.
@MainActor
final class RefreshMarkView: UIView {
    /// How far the page is pulled before the halves have closed.
    private static let fullPull: CGFloat = 80
    /// One beat of the turning: half a turn.
    private static let beat: CFTimeInterval = 0.72
    /// The mark's height on screen; its width follows the 82.56 x 100 proportions.
    private static let markHeight: CGFloat = 28
    /// How far the halves stand apart before the pull begins, and how far they part at each beat.
    private static let spread: CGFloat = 15
    private static let breath: CGFloat = 4

    /// Scales and fades the whole mark (the pull, the pop, the end).
    private let pop = CALayer()
    /// Turns the mark, and carries its glow.
    private let turn = CALayer()
    private let halves: [CAShapeLayer]
    /// The way each half goes when the halves part: from the mark's middle towards the half's own.
    private let away: [CGVector]

    /// When the turning began, while the page reloads.
    private var spinBegan: CFTimeInterval?
    /// The page is going back to rest after a reload: the pull shows nothing until it gets there.
    private var settling = false
    private var shown: CGFloat = 0

    /// The mark's colour: the accent of the look in force.
    var tint: UIColor = .tintColor {
        didSet {
            guard tint != oldValue else { return }
            CATransaction.begin()
            CATransaction.setDisableActions(true)
            halves.forEach { $0.fillColor = tint.cgColor }
            turn.shadowColor = tint.cgColor
            CATransaction.commit()
        }
    }

    override init(frame: CGRect) {
        let scale = Self.markHeight / 100
        let size = CGSize(width: 82.56 * scale, height: Self.markHeight)
        var halves: [CAShapeLayer] = []
        var away: [CGVector] = []
        // The path data is the two halves one after the other, each closed with a Z.
        for part in SID_MARK_PATH.split(separator: "Z") {
            let path = SVGPath.parse(String(part) + "Z").applying(CGAffineTransform(scaleX: scale, y: scale)).cgPath
            let half = CAShapeLayer()
            half.frame = CGRect(origin: .zero, size: size)
            half.path = path
            halves.append(half)
            let box = path.boundingBoxOfPath
            let dx = box.midX - size.width / 2
            let dy = box.midY - size.height / 2
            let length = max(0.001, (dx * dx + dy * dy).squareRoot())
            away.append(CGVector(dx: dx / length, dy: dy / length))
        }
        self.halves = halves
        self.away = away
        super.init(frame: frame)
        isUserInteractionEnabled = false
        isAccessibilityElement = false
        backgroundColor = .clear
        pop.bounds = CGRect(origin: .zero, size: size)
        turn.frame = pop.bounds
        turn.shadowOffset = .zero
        turn.shadowRadius = 7
        turn.shadowColor = tint.cgColor
        for half in halves {
            half.fillColor = tint.cgColor
            turn.addSublayer(half)
        }
        pop.addSublayer(turn)
        layer.addSublayer(pop)
        show(0)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    override func layoutSubviews() {
        super.layoutSubviews()
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        pop.position = CGPoint(x: bounds.midX, y: bounds.midY)
        CATransaction.commit()
    }

    // MARK: The pull

    /// The page is pulled `distance` points past its top (0 or less at rest).
    func pulled(_ distance: CGFloat) {
        guard spinBegan == nil else { return }
        if settling {
            if distance <= 1 {
                settling = false
                shown = 0
            }
            return
        }
        let progress = max(0, distance / Self.fullPull)
        guard progress > 0 || shown > 0 else { return }
        shown = progress
        show(progress)
    }

    /// Draws the pull: `progress` from 0 (nothing pulled: the halves apart, turned back half a turn, small and clear) to 1
    /// (the mark whole). The halves ease in, fast at first and settling at the end.
    private func show(_ progress: CGFloat, animated: Bool = false) {
        let p = min(max(progress, 0), 1)
        let eased = 1 - pow(1 - p, 3)
        CATransaction.begin()
        CATransaction.setDisableActions(!animated)
        if animated { CATransaction.setAnimationDuration(0.18) }
        pop.opacity = Float(min(1, p * 1.8))
        let size = 0.5 + 0.5 * eased
        pop.transform = CATransform3DMakeScale(size, size, 1)
        turn.transform = CATransform3DMakeRotation(-(1 - eased) * .pi, 0, 0, 1)
        turn.shadowOpacity = Float(0.3 * eased)
        let spread = (1 - eased) * Self.spread
        for (half, way) in zip(halves, away) {
            half.transform = CATransform3DMakeTranslation(way.dx * spread, way.dy * spread, 0)
        }
        CATransaction.commit()
    }

    // MARK: The reload

    /// The release reloads the page: the halves lock with a pop, and the mark turns until `endRefreshing`.
    func beginRefreshing() {
        guard spinBegan == nil else { return }
        settling = false
        shown = 1
        show(1, animated: true)
        sidHaptic(.medium)
        spinBegan = CACurrentMediaTime()

        let bounce = CASpringAnimation(keyPath: "transform.scale")
        bounce.fromValue = 1.28
        bounce.toValue = 1
        bounce.damping = 9
        bounce.stiffness = 260
        bounce.duration = bounce.settlingDuration
        pop.add(bounce, forKey: "bounce")

        if UIAccessibility.isReduceMotionEnabled {
            pop.add(beating("opacity", [1, 0.45, 1], beats: 2), forKey: "spin")
            return
        }
        // Half a turn a beat, a touch past and back, as a spring would; each beat adds to the last.
        let spin = beating("transform.rotation.z", [0, CGFloat.pi * 1.07, CGFloat.pi], keyTimes: [0, 0.74, 1])
        spin.isCumulative = true
        turn.add(spin, forKey: "spin")
        turn.add(beating("shadowOpacity", [0.3, 0.65, 0.3]), forKey: "glow")
        for (half, way) in zip(halves, away) {
            let apart = CGSize(width: way.dx * Self.breath, height: way.dy * Self.breath)
            let values = [CGSize.zero, apart, .zero].map { NSValue(cgSize: $0) }
            half.add(beating("transform.translation", values), forKey: "part")
        }
    }

    /// How long until the turning mark is at the end of a beat, whole and upright, where it can stop without a jump. It
    /// turns one beat at least, so that a page that reloads from the cache at once still shows it.
    var untilRest: TimeInterval {
        guard let began = spinBegan else { return 0 }
        let elapsed = CACurrentMediaTime() - began
        let slack: CFTimeInterval = 0.05
        if elapsed < Self.beat - slack { return Self.beat - elapsed }
        if UIAccessibility.isReduceMotionEnabled { return 0 }
        let left = Self.beat - elapsed.truncatingRemainder(dividingBy: Self.beat)
        return left < slack || left > Self.beat - slack ? 0 : left
    }

    /// The page has reloaded: the turning stops (at the end of a beat, see `untilRest`, so nothing moves) and the mark sinks
    /// back into the page.
    func endRefreshing() {
        guard spinBegan != nil else { return }
        spinBegan = nil
        settling = true
        shown = 0
        pop.removeAnimation(forKey: "spin")
        turn.removeAnimation(forKey: "spin")
        turn.removeAnimation(forKey: "glow")
        halves.forEach { $0.removeAnimation(forKey: "part") }
        CATransaction.begin()
        CATransaction.setAnimationDuration(0.24)
        CATransaction.setAnimationTimingFunction(CAMediaTimingFunction(name: .easeIn))
        pop.opacity = 0
        pop.transform = CATransform3DMakeScale(0.4, 0.4, 1)
        turn.shadowOpacity = 0
        CATransaction.commit()
    }

    /// An animation of `keyPath` through `values` that repeats every `beats` beats for as long as the page reloads.
    private func beating(_ keyPath: String, _ values: [Any], keyTimes: [NSNumber]? = nil, beats: Double = 1)
        -> CAKeyframeAnimation
    {
        let animation = CAKeyframeAnimation(keyPath: keyPath)
        animation.values = values
        animation.keyTimes = keyTimes ?? (0..<values.count).map { NSNumber(value: Double($0) / Double(max(1, values.count - 1))) }
        animation.timingFunctions = Array(repeating: CAMediaTimingFunction(name: .easeInEaseOut), count: max(1, values.count - 1))
        animation.duration = Self.beat * beats
        animation.repeatCount = .infinity
        // Kept when the app goes to the background and comes back while the page still loads.
        animation.isRemovedOnCompletion = false
        return animation
    }
}
