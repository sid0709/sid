import SwiftUI
import UIKit

/// A short message over the page with at most one action, for example "Tab closed · Undo".
struct ChromeToast: Identifiable {
    let id = UUID()
    let text: String
    let actionLabel: String?
    let action: (() -> Void)?
}

/// What the bars are doing: slid away while the page is read, and the message shown over the page. The Android app has the
/// same (`ChromeState`).
@MainActor
final class ChromeState: ObservableObject {
    /// The bars are away because the page is being read.
    @Published private(set) var collapsed = false
    @Published private(set) var toast: ChromeToast?

    /// What `collapsed` will be: it is published a moment after the page's scrolling says so, never from inside a layout pass.
    private var wanted = false
    /// How far the page has moved the same way since it last turned, in points.
    private var travelled: CGFloat = 0
    /// Scrolling caused by the bars moving (the page gets taller or shorter) is not read as the person's.
    private var holdUntil: TimeInterval = 0

    private static let holdSeconds: TimeInterval = 0.45

    /// The page scrolled from `previousY` to `y`. Down by more than 30 pt hides the bars, up by more than 18 pt shows them;
    /// the top and the end of the page always show them.
    func scrolled(y: CGFloat, previousY: CGFloat, viewport: CGFloat, content: CGFloat) {
        if CACurrentMediaTime() < holdUntil { return }
        let delta = y - previousY
        if delta == 0 { return }
        let atEnd = y + viewport >= content - 4
        if y <= 6 || atEnd {
            travelled = 0
            set(false)
            return
        }
        if (delta > 0) != (travelled > 0) { travelled = 0 }
        travelled += delta
        if travelled > 30 {
            set(true)
        } else if travelled < -18 {
            set(false)
        }
    }

    /// Shows the bars (a page was opened, the address is being typed, the little pill was tapped).
    func reveal() {
        travelled = 0
        set(false)
    }

    private func set(_ value: Bool) {
        guard wanted != value else { return }
        wanted = value
        holdUntil = CACurrentMediaTime() + Self.holdSeconds
        DispatchQueue.main.async { [weak self] in self?.collapsed = value }
    }

    /// Puts a message over the page. A message that came from the store was announced by it already (`announce` false).
    func showToast(_ text: String, actionLabel: String? = nil, announce: Bool = true, action: (() -> Void)? = nil) {
        toast = ChromeToast(text: text, actionLabel: actionLabel, action: action)
        if announce { UIAccessibility.post(notification: .announcement, argument: text) }
    }

    func dismissToast(_ shown: ChromeToast) {
        if toast?.id == shown.id { toast = nil }
    }
}
