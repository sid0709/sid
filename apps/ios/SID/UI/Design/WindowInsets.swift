import SwiftUI
import UIKit

// The window's safe area, for the parts of the app that are drawn edge to edge.

/// The safe area of the app's window, read from UIKit: the status bar and the notch above, the home indicator's zone below,
/// and the side the notch is on when the phone is held sideways (`env(safe-area-inset-*)` in the design's CSS). SwiftUI
/// hands these only to views that sit inside the safe area; a screen, a bar or a sheet that is drawn to the edges of the
/// screen reads them here, so that all of them keep clear of the same numbers. Zero until a window is on screen.
@MainActor
func windowInsets() -> EdgeInsets {
    let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
    let scene = scenes.first { $0.activationState == .foregroundActive } ?? scenes.first
    let insets = scene?.keyWindow?.safeAreaInsets ?? .zero
    return EdgeInsets(top: insets.top, leading: insets.left, bottom: insets.bottom, trailing: insets.right)
}

/// The bottom of `windowInsets()`: the home indicator's zone, 0 on a phone with a Home button. The design's `--sb` is this
/// but at least 8 pt, `max(sheetBottomInset(), 8)`; a bar that already stands 8 pt clear needs `max(0, 8 - sheetBottomInset())`.
@MainActor
func sheetBottomInset() -> CGFloat { windowInsets().bottom }

/// The design's `--sb`: the room kept under content for the gesture bar, 8 pt at least.
@MainActor
func safeBottom() -> CGFloat { max(windowInsets().bottom, 8) }

/// The height of the app's window in points (the screen's, before a window is on screen).
@MainActor
func windowHeight() -> CGFloat {
    let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
    let scene = scenes.first { $0.activationState == .foregroundActive } ?? scenes.first
    return scene?.keyWindow?.bounds.height ?? scene?.screen.bounds.height ?? 800
}
