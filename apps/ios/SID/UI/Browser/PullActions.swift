import Combine
import UIKit

/// What the pull-down picker does when the finger lets go.
enum PullChoice: Equatable {
    case newTab, reload, close
}

/// Chrome's pull-down action picker, behind a setting that is off by default (`ChromePrefs.pullActions`): pull the page
/// down past its top and three actions show, new tab, reload and close tab; slide left or right to pick one, let go to do it.
/// Straight down and let go reloads. While it is on, the page's `UIRefreshControl` is taken off; while it is off (and
/// before it was ever turned on) nothing of this exists, and the pull is Sid's own pull-to-refresh (`RefreshMarkView`).
@MainActor
final class PullActions: NSObject {
    /// How far the page is pulled before the actions are ready, and how far the finger slides to pick a side.
    private static let armAt: CGFloat = 72
    private static let sideStep: CGFloat = 40

    private weak var page: PageController?
    private let band = PullActionsView()
    private var armed = false
    private var anchorX: CGFloat = 0
    private(set) var choice = PullChoice.reload

    var tint: UIColor {
        get { band.tint }
        set { band.tint = newValue }
    }

    init(page: PageController) {
        self.page = page
        super.init()
        let scroll = page.webView.scrollView
        scroll.refreshControl = nil
        page.webView.addSubview(band)
        scroll.panGestureRecognizer.addTarget(self, action: #selector(panned(_:)))
    }

    /// Takes the picker away and gives the page its pull-to-refresh back.
    func remove() {
        guard let page else { return }
        page.webView.scrollView.panGestureRecognizer.removeTarget(self, action: #selector(panned(_:)))
        band.removeFromSuperview()
        page.webView.scrollView.refreshControl = page.refreshControl
    }

    /// The page moved: the band between the bar and the page's top follows the pull, and the finger picks the action.
    func pulled(_ scroll: UIScrollView) {
        let inset = scroll.adjustedContentInset
        let distance = max(0, -(scroll.contentOffset.y + inset.top))
        band.frame = CGRect(x: 0, y: inset.top, width: scroll.bounds.width, height: distance)
        let pan = scroll.panGestureRecognizer
        let dragging = pan.state == .began || pan.state == .changed
        if dragging && distance >= Self.armAt {
            let x = pan.location(in: band).x
            if !armed {
                armed = true
                anchorX = x
                choice = .reload
                sidHaptic(.light)
            }
            let dx = x - anchorX
            let next: PullChoice = dx < -Self.sideStep ? .newTab : dx > Self.sideStep ? .close : .reload
            if next != choice {
                choice = next
                sidHaptic(.light)
            }
        } else if dragging && armed && distance < Self.armAt * 0.6 {
            // Pushed back up: nothing will happen on letting go.
            armed = false
        }
        band.show(progress: min(1, distance / Self.armAt), armed: armed, choice: choice)
    }

    @objc private func panned(_ pan: UIPanGestureRecognizer) {
        switch pan.state {
        case .ended:
            let picked = armed ? choice : nil
            armed = false
            band.show(progress: 0, armed: false, choice: .reload)
            if let picked, let page {
                sidHaptic(.medium)
                page.host?.pullAction(page, picked)
            }
        case .cancelled, .failed:
            armed = false
        default:
            break
        }
    }
}

/// The band the picker draws in the room the pull opens: three round buttons, the chosen one filled with the accent colour
/// and named under it. It takes no touch.
@MainActor
final class PullActionsView: UIView {
    private let buttons: [(choice: PullChoice, circle: UIView, icon: UIImageView)]
    private let label = UILabel()

    var tint: UIColor = .tintColor {
        didSet { paint() }
    }

    private var shownChoice = PullChoice.reload
    private var shownArmed = false

    override init(frame: CGRect) {
        let items: [(PullChoice, String)] = [(.newTab, "plus"), (.reload, "arrow.clockwise"), (.close, "xmark")]
        buttons = items.map { choice, symbol in
            let circle = UIView()
            circle.layer.cornerRadius = 22
            circle.layer.cornerCurve = .circular
            let icon = UIImageView(image: UIImage(
                systemName: symbol, withConfiguration: UIImage.SymbolConfiguration(pointSize: 17, weight: .semibold)))
            icon.contentMode = .center
            circle.addSubview(icon)
            return (choice, circle, icon)
        }
        super.init(frame: frame)
        isUserInteractionEnabled = false
        clipsToBounds = true
        buttons.forEach { addSubview($0.circle) }
        label.font = .systemFont(ofSize: 12, weight: .semibold)
        label.textAlignment = .center
        addSubview(label)
        isAccessibilityElement = false
        alpha = 0
        paint()
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    override func layoutSubviews() {
        super.layoutSubviews()
        let size: CGFloat = 44
        let gap: CGFloat = 32
        let midY = max(size / 2 + 6, bounds.height / 2 - 8)
        for (index, button) in buttons.enumerated() {
            let x = bounds.midX + CGFloat(index - 1) * (size + gap)
            button.circle.bounds = CGRect(x: 0, y: 0, width: size, height: size)
            button.circle.center = CGPoint(x: x, y: midY)
            button.icon.frame = button.circle.bounds
        }
        label.frame = CGRect(x: 0, y: midY + size / 2 + 4, width: bounds.width, height: 16)
    }

    func show(progress: CGFloat, armed: Bool, choice: PullChoice) {
        alpha = progress
        let scale = 0.6 + 0.4 * progress
        for button in buttons { button.circle.transform = CGAffineTransform(scaleX: scale, y: scale) }
        guard armed != shownArmed || choice != shownChoice else { return }
        shownArmed = armed
        shownChoice = choice
        UIView.animate(withDuration: 0.15) { self.paint() }
    }

    private func paint() {
        for button in buttons {
            let chosen = shownArmed && button.choice == shownChoice
            button.circle.backgroundColor = chosen ? tint : UIColor.secondarySystemFill
            button.icon.tintColor = chosen ? .white : tint
        }
        label.textColor = tint
        label.text = shownArmed ? Self.name(shownChoice) : nil
    }

    private static func name(_ choice: PullChoice) -> String {
        switch choice {
        case .newTab: t("ios_pull_new_tab")
        case .reload: t("ios_pull_reload")
        case .close: t("ios_pull_close")
        }
    }
}

extension PageController {
    /// Follows the setting: the picker is made when it is turned on and taken away when it is turned off.
    func watchPullSetting() {
        pullSetting = ChromePrefs.shared.$pullActions
            .removeDuplicates()
            .receive(on: DispatchQueue.main)
            .sink { [weak self] on in
                MainActor.assumeIsolated { self?.setPullActions(on) }
            }
    }

    private func setPullActions(_ on: Bool) {
        if on, pullActions == nil {
            let picker = PullActions(page: self)
            picker.tint = lookAccent
            pullActions = picker
        } else if !on, let picker = pullActions {
            picker.remove()
            pullActions = nil
        }
    }
}

extension BrowserStore {
    /// What the pull-down picker chose on a page: a new tab (private when the page is), the page again, or closing its tab.
    func pullAction(_ page: PageController, _ choice: PullChoice) {
        guard pages[page.tabID] === page else { return }
        switch choice {
        case .newTab: openTab("", inPrivate: page.isPrivate)
        case .reload: reload(page)
        case .close: closeTab(page.tabID)
        }
    }
}
