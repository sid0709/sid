import UIKit

extension PageController {
    /// What the page shows on the screen right now, taken at once (WebKit's own snapshot takes a moment, and the switcher
    /// would show the page as it was before): nil when the page is not on the screen or could not be drawn. At most 420 pt
    /// wide, as WebKit's snapshot is.
    func screenPicture() -> UIImage? {
        let view = webView
        let bounds = view.bounds
        guard view.window != nil, bounds.width > 0, bounds.height > 0 else { return nil }
        let width = min(bounds.width, 420)
        let size = CGSize(width: width, height: bounds.height * width / bounds.width)
        let format = UIGraphicsImageRendererFormat.preferred()
        format.opaque = true
        var drawn = false
        let image = UIGraphicsImageRenderer(size: size, format: format).image { _ in
            drawn = view.drawHierarchy(in: CGRect(origin: .zero, size: size), afterScreenUpdates: false)
        }
        return drawn ? image : nil
    }
}
