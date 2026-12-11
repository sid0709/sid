import SwiftUI
import UIKit

// Shake to summarize and pinch to summarize: two more ways to ask Sid for the summary of the page in front, the same one
// its button's menu gives (`SidModel.summarize`). Each has a switch in Settings (Sid). Neither works in a private tab, on
// the new tab page, while an address is typed or the keyboard is up, or while a menu, a sheet or the lasso is open.

extension Notification.Name {
    /// The device was shaken (posted by every window, see below).
    static let sidDeviceShaken = Notification.Name("sid.gesture.shaken")
    /// A page was pinched in while it was at its smallest zoom (`object`: its `PageController`).
    static let sidPagePinchedIn = Notification.Name("sid.gesture.pinchedIn")
}

extension UIWindow {
    /// A shake goes up the responder chain from the first responder, so it reaches the window after the views and their
    /// controllers had their turn; it then goes on to the application as before (a text field's Shake to Undo is the
    /// system's, and the screen ignores shakes while the keyboard is up).
    override open func motionEnded(_ motion: UIEvent.EventSubtype, with event: UIEvent?) {
        if motion == .motionShake { NotificationCenter.default.post(name: .sidDeviceShaken, object: self) }
        super.motionEnded(motion, with: event)
    }
}

/// Whether a shake or a pinch may ask for a summary now. Apart from the views so that it can be tested.
struct SidGestureGate {
    /// The least time between two summaries asked by a gesture: a shake is often felt twice.
    static let pause: TimeInterval = 2

    var sidOn: Bool
    var switchOn: Bool
    var privateTab: Bool
    var onPage: Bool
    /// An address is typed, the keyboard is up, or a menu, a sheet or the lasso is open.
    var busy: Bool
    var sinceLast: TimeInterval

    var allows: Bool { sidOn && switchOn && !privateTab && onPage && !busy && sinceLast >= Self.pause }
}

/// How far a pinch has to close, over a page that cannot zoom out any more, before it counts.
enum SidPinch {
    /// The pinch's scale (1 at the start; the fingers' distance over the first) at which it counts.
    static let threshold: CGFloat = 0.6

    /// The page shows at its smallest zoom (WebKit has nothing left to zoom out), allowing for rounding.
    static func atMinimum(zoom: CGFloat, minimum: CGFloat) -> Bool { zoom <= minimum * 1.02 + 0.001 }

    static func closed(scale: CGFloat) -> Bool { scale > 0 && scale <= threshold }
}

/// Watches two-finger pinches on one tab's web view, alongside WebKit's own (which still zooms an enlarged page): a pinch
/// that starts with the page at its smallest zoom and closes past `SidPinch.threshold` taps the Taptic Engine once, and
/// letting go there posts `sidPagePinchedIn`. Spreading the fingers again before letting go calls it off.
@MainActor
final class SidPinchWatcher: NSObject, UIGestureRecognizerDelegate {
    private weak var page: PageController?
    private var startedAtMinimum = false
    private var armed = false

    init(page: PageController) {
        self.page = page
        super.init()
        let pinch = UIPinchGestureRecognizer(target: self, action: #selector(pinched(_:)))
        pinch.cancelsTouchesInView = false
        pinch.delaysTouchesEnded = false
        pinch.delegate = self
        page.webView.addGestureRecognizer(pinch)
    }

    @objc private func pinched(_ pinch: UIPinchGestureRecognizer) {
        guard let page, !page.isPrivate, ChromePrefs.shared.sidOn, ChromePrefs.shared.sidPinch else { return }
        let scroll = page.webView.scrollView
        switch pinch.state {
        case .began:
            startedAtMinimum = SidPinch.atMinimum(zoom: scroll.zoomScale, minimum: scroll.minimumZoomScale)
            armed = false
        case .changed:
            guard startedAtMinimum else { return }
            let closed = SidPinch.closed(scale: pinch.scale)
            if closed, !armed { sidHaptic(.light) }
            armed = closed
        case .ended:
            if startedAtMinimum, armed, SidPinch.closed(scale: pinch.scale) {
                NotificationCenter.default.post(name: .sidPagePinchedIn, object: page)
            }
            startedAtMinimum = false
            armed = false
        default:
            startedAtMinimum = false
            armed = false
        }
    }

    nonisolated func gestureRecognizer(
        _ gestureRecognizer: UIGestureRecognizer, shouldRecognizeSimultaneouslyWith other: UIGestureRecognizer
    ) -> Bool {
        true
    }
}

/// Puts the two gestures on the browser screen: a shake, or a pinch on the page in front, opens Sid's sheet with the
/// summary of the page. `busy` is what the screen knows of itself (an address typed, its menu open).
struct SidGestureTriggers: ViewModifier {
    @EnvironmentObject private var store: BrowserStore
    @ObservedObject private var prefs = ChromePrefs.shared
    @ObservedObject var model: SidModel
    let busy: Bool
    @State private var keyboardUp = false
    @State private var last = Date.distantPast

    func body(content: Content) -> some View {
        content
            .onReceive(NotificationCenter.default.publisher(for: .sidDeviceShaken)) { _ in trigger(prefs.sidShake) }
            .onReceive(NotificationCenter.default.publisher(for: .sidPagePinchedIn)) { note in
                guard let page = note.object as? PageController, page === store.activePage else { return }
                trigger(prefs.sidPinch)
            }
            .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardWillShowNotification)) { _ in
                keyboardUp = true
            }
            .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardWillHideNotification)) { _ in
                keyboardUp = false
            }
    }

    private func trigger(_ switchOn: Bool) {
        let gate = SidGestureGate(
            sidOn: prefs.sidOn, switchOn: switchOn, privateTab: store.state.privateMode, onPage: model.onPage,
            busy: busy || keyboardUp || model.open || model.lasso || store.overlay != nil,
            sinceLast: Date.now.timeIntervalSince(last))
        guard gate.allows else { return }
        last = .now
        sidHaptic(.medium)
        model.summarize()
    }
}
