import SwiftUI
import UIKit

/// What lies behind the status bar over a web page: the page's own ground, so that the page seems to run to the top of the
/// screen as it does in Safari, with no band of another colour above it. The screen's ground (`fallback`) stays where the
/// page has no ground of its own yet, or where its colour would hide the status bar's text: the text is dark in the light
/// look and light in the dark one, and it keeps at least the 4.5 : 1 contrast of WCAG over the ground.
struct StatusGround: View {
    @ObservedObject var page: PageController
    let fallback: Color
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        let color = ground
        Rectangle()
            .fill(color)
            .animation(.easeInOut(duration: 0.25), value: color)
    }

    private var ground: Color {
        guard let color = page.groundColor, let (luminance, alpha) = color.luminanceAndAlpha, alpha > 0.98 else {
            return fallback
        }
        // Black text keeps 4.5 : 1 over a ground of luminance 0.175 and more, white text over 0.183 and less.
        let readable = scheme == .dark ? luminance <= 0.18 : luminance >= 0.18
        return readable ? Color(uiColor: color) : fallback
    }
}

private extension UIColor {
    /// The relative luminance of WCAG (0 black, 1 white) and the opacity; nil when the colour cannot be read as RGB.
    var luminanceAndAlpha: (CGFloat, CGFloat)? {
        var red: CGFloat = 0, green: CGFloat = 0, blue: CGFloat = 0, alpha: CGFloat = 0
        guard getRed(&red, green: &green, blue: &blue, alpha: &alpha) else { return nil }
        func linear(_ channel: CGFloat) -> CGFloat {
            let c = min(max(channel, 0), 1)
            return c <= 0.04045 ? c / 12.92 : pow((c + 0.055) / 1.055, 2.4)
        }
        return (0.2126 * linear(red) + 0.7152 * linear(green) + 0.0722 * linear(blue), alpha)
    }
}
