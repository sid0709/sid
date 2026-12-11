import UIKit
import WebKit

/// What a tab's web view asks of the app. Implemented by `BrowserStore`; always called on the main thread.
@MainActor
protocol PageHost: AnyObject {
    /// The page's address, title, loading state or history changed.
    func pageChanged(_ page: PageController)

    /// A load of the main frame started.
    func pageStarted(_ page: PageController, url: String)

    /// A load of the main frame ended (well or badly).
    func pageFinished(_ page: PageController, url: String)

    /// The pull-to-refresh gesture asks for the page again.
    func reload(_ page: PageController)

    /// The HTTPS address to load in place of an HTTP one, or nil.
    func upgrade(_ page: PageController, url: String) -> String?

    /// The site is to be asked for as a computer's page.
    func wantsDesktop(_ url: String) -> Bool

    /// Puts the blocker's rules on the page, or takes them off, for the site about to load.
    func prepareBlocking(_ page: PageController, for url: String)

    /// A load of the main frame failed: shows the error page.
    func loadFailed(_ page: PageController, failingURL: String, error: NSError)

    /// A link the page cannot show (mailto:, tel:, other apps' schemes). Only after a tap.
    func openOutside(_ url: URL)

    /// The link on the proceed page was chosen: loads the HTTP address in the tab. Returns whether it was one.
    func proceedOverHttp(_ page: PageController, link: String) -> Bool

    /// A page opens a window: returns the page of a new tab built with `configuration`, or nil to refuse.
    func createWindow(from page: PageController, configuration: WKWebViewConfiguration) -> PageController?

    /// The page closes its own window (`window.close()`).
    func closeWindow(_ page: PageController)

    /// A site asks for the camera or the microphone.
    func mediaCapture(
        _ page: PageController, origin: WKSecurityOrigin, type: WKMediaCaptureType,
        decide: @escaping (WKPermissionDecision) -> Void
    )

    /// The page's navigation turned into a download.
    func downloadBegan(_ page: PageController, download: WKDownload)

    /// A touch stayed on a link or an image.
    func longPress(_ page: PageController, target: LinkTarget)

    /// The web view's process ended: the page is dead.
    func contentProcessEnded(_ page: PageController)

    /// The pull-down action picker chose what to do (`PullActions.swift`).
    func pullAction(_ page: PageController, _ choice: PullChoice)
}
