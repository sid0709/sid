import Combine
import SwiftUI

/// What the orb shows. One state, drawn the same everywhere (dock, hero, notifications).
enum AgOrbState { case idle, think, run, needs, listen, done }

/// The sheets of the home.
enum AgSheet {
    /// When and where to run: the pass at `threadIndex`, or (with `mission`) where a running mission carries on.
    case where_(threadIndex: Int, mission: AgMission?)
    case node(String)
    case memory
    case memEdit(String)
    case detail(AgMission)
    case help
    case intro
    case modes
    case confirm(label: String, onOk: () -> Void)
}

func initialPane(_ scene: AgScene) -> Int {
    switch scene {
    case .today: return 0
    case .msApprove, .msChoose, .msPerson, .msError, .msRevoked, .msRun, .msDone, .msSched, .detail: return 2
    default: return 1
    }
}

func missionsFor(_ scene: AgScene) -> [AgMission] {
    switch scene {
    case .msApprove, .lock: return [AgData.approve()]
    case .msChoose: return [AgData.choose()]
    case .msPerson: return [AgData.blocked(.login)]
    case .msError: return [AgData.blocked(.site)]
    case .msRevoked: return [AgData.blocked(.perm)]
    case .msRun: return AgData.running()
    case .msDone, .detail: return AgData.finished()
    default: return []
    }
}

/// Everything the home shows and lets you touch. It only holds what the screens need to react to taps and drags;
/// nothing here reaches the browser core or the agent harness, except in the live home (`hub`, AgentLive.swift), where
/// the missions are the agent's. The little "behaviours" that make the demo feel alive are in AgentActions.swift.
@MainActor
final class AgentState: ObservableObject {
    let scene: AgScene
    /// The agent behind the live home; none for the design's review screens.
    let hub: AgentHub?
    /// The live missions shown, newest first, and the Sid pane's card of each started here.
    var liveIds: [String] = []
    var liveCards: [String: Int] = [:]
    /// The runs whose answer the Sid pane shows already, and the missions dropped from the home.
    var answered: Set<String> = []
    var dropped: Set<String> = []
    var liveWatch: AnyCancellable?
    var previewWatch: AnyCancellable?
    /// Closes the home, back to the browser and the tab the agent works in.
    var exit: (() -> Void)?

    @Published var nodes = AgData.nodes
    @Published var mems = AgData.mems
    @Published var cut: [String] = []
    @Published var thread: [AgTh]
    @Published var today = AgData.today
    @Published var sched = AgData.sched
    @Published var missions: [AgMission]
    @Published var hist = AgData.hist

    @Published var pane: Int
    @Published var sheet: AgSheet? = nil
    @Published var leashPop = false
    @Published var xray = false
    @Published var lock = false
    @Published var amnesia = false
    @Published var leash = 1
    @Published var eye = 0
    @Published var flashId: String? = nil

    /// Which part of the missions pane to scroll to once ("sched" or "fin").
    @Published var msScroll: String?

    // the dinner questions: what was answered so far
    var people = 0
    var minutes = 0

    // a to-do dragged towards Sid's orb (positions are in the home's coordinate space, named "agentHome")
    @Published var dragTitle: String? = nil
    @Published var dragAt: CGPoint = .zero
    @Published var orbRect: CGRect = .zero
    var hitPad: CGFloat = 26
    var catching: Bool { dragTitle != nil && orbRect.insetBy(dx: -hitPad, dy: -hitPad).contains(dragAt) }

    /// While a child is handling a horizontal drag (the slider, a handle, the option cards) the pager must not move.
    var pagerLocked = false

    @Published var toastMsg = ""
    @Published var toastSub = ""
    @Published var toastLabel: String? = nil
    @Published var toastGen = 0
    var toastFn: (() -> Void)? = nil

    init(scene: AgScene, hub: AgentHub? = nil) {
        self.scene = scene
        self.hub = hub
        thread = hub == nil ? threadFor(scene) : [.note(LIVE_HELLO, chips: [])]
        missions = hub == nil ? missionsFor(scene) : []
        pane = initialPane(scene)
        switch scene {
        case .msDone: msScroll = "fin"
        case .msSched: msScroll = "sched"
        default: msScroll = nil
        }
        if hub == nil {
            openScene()
        } else {
            // The live home has no sample day, schedule or record.
            today = []
            sched = []
            hist = []
            startLive()
        }
    }

    func toast(_ msg: String, sub: String = "", label: String? = nil, fn: (() -> Void)? = nil) {
        toastMsg = msg
        toastSub = sub
        toastLabel = label
        toastFn = fn
        toastGen += 1
    }

    var attention: [AgMission] { missions.filter { $0.state == .needs || $0.state == .blocked || $0.state == .error } }
    var running: [AgMission] { missions.filter { $0.state == .running || $0.state == .paused || $0.state == .queued } }
    var finished: [AgMission] { missions.filter { $0.state == .done || $0.state == .stopped } }

    var hot: Set<String> {
        Set(missions.filter { $0.state == .running || $0.state == .needs || $0.state == .paused }.flatMap { $0.use })
    }

    var orb: AgOrbState {
        if !attention.isEmpty { return .needs }
        if missions.contains(where: { $0.state == .running }) { return .run }
        return .idle
    }

    var todayBadge: Int { today.filter { !$0.done && $0.mission != nil && !$0.bySid && !$0.running }.count }
    var webOn: Bool { node("web").on }

    /// The Sid pane makes room for a pass or a question: the hero gets small.
    var focus: Bool {
        switch thread.last {
        case .pass, .ask: return true
        default: return false
        }
    }

    func node(_ id: String) -> AgNode { nodes.first { $0.id == id }! }

    func setNode(_ id: String, on: Bool, perm: Int? = nil) {
        guard let i = nodes.firstIndex(where: { $0.id == id }) else { return }
        nodes[i].on = on
        if let perm { nodes[i].perm = perm }
    }

    /// The overlays a scene opens straight away.
    private func openScene() {
        switch scene {
        case .where: sheet = .where_(threadIndex: thread.lastIndex(where: { if case .pass = $0 { return true } else { return false } }) ?? 0, mission: nil)
        case .xray: xray = true
        case .node: sheet = .node("mail")
        case .leash: leashPop = true
        case .mem: sheet = .memory
        case .memEdit: sheet = .memEdit("quick")
        case .detail: sheet = .detail(AgData.detail())
        case .lock: lock = true
        case .intro: sheet = .intro
        case .help: sheet = .help
        case .modes: sheet = .modes
        case .msRevoked: setNode("mail", on: false)
        default: break
        }
    }
}
