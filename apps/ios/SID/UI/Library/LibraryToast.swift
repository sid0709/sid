import SwiftUI
import UIKit

private enum ToastMetrics {
    /// How long a toast stays (the design's 3.2 s).
    static let seconds = 3.2
    /// Where the design lifts a toast above the foot of the screen when the address bar and toolbar sit at the bottom.
    static let aboveBars: CGFloat = 128
    /// The same when the address bar is at the top and only the toolbar's room is kept.
    static let aboveToolbar: CGFloat = 64
}

/// The toast's own colours: the design inverts them, so a toast stands out from the page in every look.
private struct ToastColors {
    let background: Color
    let ink: Color

    static let light = ToastColors(background: Color(hex: 0x1D2433), ink: Color(hex: 0xF2F5FB))
    static let dark = ToastColors(background: Color(hex: 0xE9EDF5), ink: Color(hex: 0x101521))
    static let priv = ToastColors(background: Color(hex: 0xE7DEFF), ink: Color(hex: 0x1B1433))
}

/// The toast layer of a page (the design's `.toast`): a short message that fades in over the foot of the page and goes
/// by itself. It stays drawn while it fades away.
struct LibraryToastHost: View {
    @Environment(\.sid) private var sid
    @Environment(\.horizontalSizeClass) private var sizeClass
    @ObservedObject private var prefs = ChromePrefs.shared
    @ObservedObject var overlays: LibraryOverlays
    @State private var drawn: LibraryToast?
    @State private var visible = false

    var body: some View {
        ZStack(alignment: .bottom) {
            if let toast = drawn {
                pill(toast)
                    .opacity(visible ? 1 : 0)
                    .animation(.libCss(0.22), value: visible)
                    .offset(y: visible ? 0 : 14)
                    .animation(.libEase(0.32), value: visible)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottom)
        .padding(.horizontal, 14)
        .padding(.bottom, lift)
        .allowsHitTesting(false)
        .task(id: overlays.toast?.id) { await follow(overlays.toast) }
    }

    /// How far above the foot of the screen the toast stands: over the bars when they are at the bottom.
    private var lift: CGFloat {
        let barsAtBottom = sizeClass != .regular && !prefs.barOnTop
        return (barsAtBottom ? ToastMetrics.aboveBars : ToastMetrics.aboveToolbar) + safeBottom()
    }

    private func follow(_ toast: LibraryToast?) async {
        if let toast {
            drawn = toast
            visible = false
            // One beat for the pill to be put in its place before it fades in.
            try? await Task.sleep(for: .milliseconds(30))
            if Task.isCancelled { return }
            visible = true
            UIAccessibility.post(notification: .announcement, argument: toast.text)
            try? await Task.sleep(for: .seconds(ToastMetrics.seconds))
            if !Task.isCancelled { overlays.dismissToast(toast) }
        } else {
            visible = false
            try? await Task.sleep(for: .milliseconds(340))
            if !Task.isCancelled { drawn = nil }
        }
    }

    private func pill(_ toast: LibraryToast) -> some View {
        let look = sid.isPrivate ? ToastColors.priv : (sid.dark ? ToastColors.dark : ToastColors.light)
        let shape = RoundedRectangle(cornerRadius: 16)
        return LibText(toast.text, size: 14, color: look.ink, height: 1.35, maxLines: 4)
            .padding(EdgeInsets(top: 12, leading: 16, bottom: 12, trailing: 14))
            .background(look.background, in: shape)
            .shadow(color: .black.opacity(0.3), radius: 17, x: 0, y: 14)
    }
}
