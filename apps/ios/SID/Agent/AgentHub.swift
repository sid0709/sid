import Combine
import Foundation
import UIKit

/// The phone's agent (docs/agent-core.md H4.5): the person's missions as the harness runs them through the bridge
/// (`MobileAgent`), on the app's web view (`AgentPage`). The screens read a mission here and send what the person does
/// (`send`); the bridge tells of each change on the run's thread, and the hub reads the mission again on the main thread.
/// One hub for the app, made with the store the first time a screen needs it.
@MainActor
final class AgentHub: ObservableObject {
    /// The missions read so far, by id, as the screens draw them.
    @Published private(set) var missions: [String: MobileMission] = [:]
    /// The preview of each mission's tab: the picture its run's last look took (docs/full-agent-harness.md §11 W4).
    @Published private(set) var previews: [String: UIImage] = [:]

    private let agent: MobileAgent
    private let page: AgentPage
    private weak var store: BrowserStore?
    private let app = AgentApp()
    private var watch: AnyCancellable?

    private static var made: AgentHub?

    static func shared(store: BrowserStore) -> AgentHub {
        if let made { return made }
        let hub = AgentHub(store: store)
        made = hub
        return hub
    }

    private init(store: BrowserStore) {
        self.store = store
        page = AgentPage(store: store)
        agent = MobileAgent(folder: Self.folder().path, settings: AgentPrefs.shared.settings, page: page, app: app)
        agent.listen(listener: AgentListener(hub: self))
        // A look's picture is made small on the run's thread, then shown.
        app.onPreview = { [weak self] mission, picture in
            guard let image = UIImage(data: picture)?.preparingThumbnail(of: CGSize(width: 640, height: 400)) else { return }
            DispatchQueue.main.async { MainActor.assumeIsolated { self?.previews[mission] = image } }
        }
        AgentPrefs.shared.onChange = { [weak self] in self?.agent.setSettings(settings: AgentPrefs.shared.settings) }
        watch = store.$state.sink { [app] state in
            app.inView = state.active.flatMap { tab in
                tab.isStartPage ? nil : MobilePageInView(address: tab.address, title: tab.title)
            }
        }
    }

    /// The Sid account the app is signed in with, for the home's top bar; none in private browsing, which has no
    /// account page.
    var account: AccountController? {
        guard let store, !store.state.privateMode else { return nil }
        return store.account
    }

    /// Opens the account's page in Settings, over the browser.
    func openAccount() {
        guard let store else { return }
        store.settingsSection = .account
        store.overlay = .settings
    }

    /// Where the agent keeps its missions and the folders of its runs.
    private static func folder() -> URL {
        let support = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
        let folder = support.appendingPathComponent("agent", isDirectory: true)
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        return folder
    }

    /// A new, empty mission.
    func open() -> String {
        agent.open()
    }

    /// The run works in this tab from now on.
    func work(in tab: UInt64) {
        page.work(in: tab)
    }

    /// A new mission on what the person asked, run in the tab in front: its id.
    func start(_ request: String) -> String {
        let mission = open()
        if let tab = store?.state.active?.id { work(in: tab) }
        send(mission, .type(text: request))
        return mission
    }

    /// The missions kept from before, most recently changed first.
    func kept(_ limit: UInt32) -> [String] {
        agent.kept(limit: limit)
    }

    /// Takes up a kept mission and reads it; false when there was none.
    @discardableResult
    func restore(_ mission: String) -> Bool {
        guard (try? agent.restore(id: mission)) == true else { return false }
        refresh(mission)
        return true
    }

    /// What the person did in a mission, carried out; nil when there is no such mission.
    @discardableResult
    func send(_ mission: String, _ intent: MobileIntent) -> MobileSent? {
        let sent = try? agent.send(id: mission, intent: intent)
        refresh(mission)
        return sent
    }

    func running(_ mission: String) -> Bool {
        agent.running(id: mission)
    }

    /// Reads a mission again, as the bridge has it now.
    func refresh(_ mission: String) {
        if let read = try? agent.mission(id: mission) { missions[mission] = read }
    }
}

/// Told of each change on the run's thread: it hands the news to the main thread, and never waits there.
private final class AgentListener: MobileAgentListener, @unchecked Sendable {
    // Touched on the main thread only.
    private weak var hub: AgentHub?

    @MainActor
    init(hub: AgentHub) {
        self.hub = hub
    }

    func changed(mission: String, seq: UInt64) {
        DispatchQueue.main.async {
            MainActor.assumeIsolated { self.hub?.refresh(mission) }
        }
    }
}

/// What the agent asks of the app besides its page: the page in view, kept as the store last showed it, so that a run's
/// thread reads it without waiting on the main thread.
private final class AgentApp: MobileAgentApp, @unchecked Sendable {
    private let lock = NSLock()
    private var kept: MobilePageInView?
    /// Where the previews go: set once, before any run.
    var onPreview: ((String, Data) -> Void)?

    var inView: MobilePageInView? {
        get { lock.withLock { kept } }
        set { lock.withLock { kept = newValue } }
    }

    func pageInView() -> MobilePageInView? {
        inView
    }

    func preview(mission: String, picture: Data) {
        onPreview?(mission, picture)
    }
}
