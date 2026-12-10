import SwiftUI
import WebKit

/// Puts a tab's web view on the screen. The web view is kept by its `PageController` for as long as the tab is
/// open; this only moves it into (and out of) the view that is on screen, and hands it the screen's own colours and
/// the word on how the page is being scrolled.
struct PageContainer: UIViewRepresentable {
    let page: PageController
    /// What shows behind the page past its ends (the screen's ground) and the pull-to-refresh spinner's colour.
    let ground: UIColor
    let accent: UIColor
    /// The room the bars take over the page: its content stays out of it.
    let insets: PageInsets
    /// Where the page is scrolled to: now, before, how much shows, how tall it is.
    let onScroll: (_ y: CGFloat, _ previousY: CGFloat, _ viewport: CGFloat, _ content: CGFloat) -> Void

    func makeUIView(context: Context) -> UIView {
        let container = UIView()
        container.backgroundColor = .clear
        return container
    }

    func updateUIView(_ container: UIView, context: Context) {
        page.setLook(ground: ground, accent: accent)
        page.setInsets(top: insets.top, bottom: insets.bottom)
        page.onScroll = onScroll
        let view = page.webView
        guard view.superview !== container else { return }
        container.subviews.forEach { $0.removeFromSuperview() }
        view.removeFromSuperview()
        view.translatesAutoresizingMaskIntoConstraints = false
        container.addSubview(view)
        NSLayoutConstraint.activate([
            view.leadingAnchor.constraint(equalTo: container.leadingAnchor),
            view.trailingAnchor.constraint(equalTo: container.trailingAnchor),
            view.topAnchor.constraint(equalTo: container.topAnchor),
            view.bottomAnchor.constraint(equalTo: container.bottomAnchor),
        ])
    }

    static func dismantleUIView(_ container: UIView, coordinator: ()) {
        container.subviews.forEach { $0.removeFromSuperview() }
    }
}
