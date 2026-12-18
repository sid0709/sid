import Foundation
import UIKit

// The shapes of what the agent screens show. They are plain values: nothing here talks to the Rust core or to the
// agent harness yet. The demo data that fills them is in AgentData.swift.

enum AgNodeKind { case app, skill, web, mem }

/// One star of the constellation: an app, a skill, the web, or the cluster of memories. u and v are 0...1 of the map.
struct AgNode: Identifiable {
    var id: String
    var kind: AgNodeKind
    var name: String
    var icon: String
    var u: CGFloat
    var v: CGFloat
    var on: Bool
    var perm: Int
    var desc: String
    var last: [String]
}

/// A link between two stars (a skill that uses an app).
let AG_LINKS: [(String, String)] = [("form", "mail"), ("sum", "note"), ("pick", "map"), ("web", "form")]

struct AgMem: Identifiable {
    var id: String
    var text: String
    var detail: String
    var source: String
    var uses: Int
    var on = true
}

struct AgTodayItem: Identifiable {
    var id: String
    var time: String
    var title: String
    var sub: String
    var src: String
    var mission: String? = nil
    var bySid = false
    var done = false
    var auto = false
    var autoOn = false
    var running = false
}

/// A stop on the route. flag is "g" for "stops and asks" and "l" for "cannot be undone", "" for a plain stop.
struct AgPhase {
    var k: String
    var a: Int
    var b: Int
    var flag: Character = " "
}

enum AgStep { case todo, doing, done }
enum AgMState { case running, paused, needs, done, stopped, error, blocked, queued }
enum AgDev { case phone, mac, cloud }
enum AgWhen { case now, later, daily, watch }
enum AgErrKind { case login, site, net, perm }

/// Why an option was suggested: tag 0 = memory, 1 = what the person just said, 2 = the page.
struct AgWhy {
    var tag: Int
    var text: String
    var neg = false
}

struct AgOpt: Identifiable {
    var id: String { k }
    var k: String
    var label: String
    var ih: Int
    var meta: [String]
    var fit: String
    var fitLevel: Int
    var why: [AgWhy]
    var primary: Bool
    var badge: String
}

struct AgConfirm {
    var title: String
    var body: String
    var site: String
    var rows: [(String, String)]
    var notes: [String]
    var primary: String
    var others: [(String, Bool)]
}

struct AgErrInfo {
    var kind: AgErrKind
    var title: String
    var why: String
    var safe: String
    var primary: String
    var node: String? = nil
}

enum AgRes {
    case rows(title: String, rows: [(String, String)])
    case items(title: String, items: [String])
    case summary(lines: [String], source: String)
}

/// A mission as the home shows it. `done` steps are finished; for running and needs the next one is in progress.
struct AgMission: Identifiable {
    var id: String
    var title: String
    var state: AgMState
    var labels: [String]
    var done: Int
    var phases: [AgPhase]
    var sites: [String]
    var use: [String]
    var device: AgDev = .phone
    var note = ""
    var stepWait = false
    var confirm: AgConfirm? = nil
    var options: [AgOpt] = []
    var optBody = ""
    /// A live mission's question that offers answers, drawn as their card (`AgentChoiceCard.swift`): the question, its
    /// answers, why it asks, and its id to answer it by. Open while the run waits for it or goes on without it.
    var ask: MobileAskId? = nil
    var askText = ""
    var why = ""
    var card: [CardChoice] = []
    /// The run goes on while the question is open, with the answer it recommends.
    var runsOn = false
    /// A live mission's tab as its run's last look saw it.
    var preview: UIImage? = nil
    /// The person took the live mission's tab over; its run waits until they give it back.
    var taken = false
    var err: AgErrInfo? = nil
    var res: AgRes? = nil
    var ago = ""
    var queueNote = ""
    var key = ""

    func step(_ i: Int) -> AgStep {
        if state == .done { return .done }
        if i < done { return .done }
        if i == done && (state == .running || state == .needs) { return .doing }
        return .todo
    }

    var stepCount: Int { labels.count }
    var current: String { labels.indices.contains(done) ? labels[done] : "" }
}

struct AgSched: Identifiable {
    var id: String
    var title: String
    var rule: String
    var watch: Bool
    var where_: AgDev
    var on: Bool
    var next: String
    var last: String
}

struct AgHist: Identifiable {
    var id: String
    var title: String
    var whenText: String
    var res: String
    var undo: String?
}

/// A plan about to start: what it will touch, where it stops, how it will run.
struct AgPassSpec {
    var key: String
    var title: String
    var can: String
    var phases: [AgPhase]
    var site: String
    var mems: [String]
    var gates: Int
    var lock: Bool
    var eta: String
    var params = ""
    var whenK: AgWhen = .now
    var where_: AgDev = .phone
    var leash = 1
}

struct AgAsk {
    var q: String
    var opts: [String]
    var idx: Int
    var total: Int
    var hint: String
}

/// The cards of the Sid pane.
enum AgTh {
    case hello(n: Int, chips: [String])
    case user(String)
    case note(String, chips: [String])
    case ask(AgAsk)
    case pass(AgPassSpec)
    case live(AgMission)
    case memQ(text: String, src: String)
    case answer(text: String, sources: [String], mode: String)
}

/// The review index: each screen can be opened directly (also by the launch argument `-sidAgentDemo <key>`).
enum AgScene: CaseIterable {
    case modes, home, pass, passLater, `where`, xray, node, today, leash, mem, memEdit
    case msApprove, msChoose, msPerson, msError, msRevoked, msRun, msDone, msSched, detail
    case lock, intro, help

    var key: String {
        switch self {
        case .modes: return "modes"
        case .home: return "home"
        case .pass: return "pass"
        case .passLater: return "pass-later"
        case .where: return "where"
        case .xray: return "xray"
        case .node: return "node"
        case .today: return "today"
        case .leash: return "leash"
        case .mem: return "mem"
        case .memEdit: return "mem-edit"
        case .msApprove: return "ms-approve"
        case .msChoose: return "ms-choose"
        case .msPerson: return "ms-person"
        case .msError: return "ms-error"
        case .msRevoked: return "ms-revoked"
        case .msRun: return "ms-run"
        case .msDone: return "ms-done"
        case .msSched: return "ms-sched"
        case .detail: return "detail"
        case .lock: return "lock"
        case .intro: return "intro"
        case .help: return "help"
        }
    }

    var label: String {
        switch self {
        case .modes: return "Compare the three modes"
        case .home: return "Sid pane · greeting"
        case .pass: return "Mission pass"
        case .passLater: return "Mission pass · daily schedule"
        case .where: return "Choose when and where"
        case .xray: return "Connection map"
        case .node: return "Connection · permissions card"
        case .today: return "Today pane"
        case .leash: return "How much to hand over"
        case .mem: return "Memory list"
        case .memEdit: return "Edit a memory"
        case .msApprove: return "Your turn · slide to approve"
        case .msChoose: return "Your turn · choose an option"
        case .msPerson: return "Blocked · login needed"
        case .msError: return "Blocked · site changed"
        case .msRevoked: return "Blocked · permission revoked"
        case .msRun: return "In progress · Mac · queued"
        case .msDone: return "Finished · record"
        case .msSched: return "Scheduled and watching"
        case .detail: return "Mission record"
        case .lock: return "Lock screen · notifications"
        case .intro: return "First run"
        case .help: return "Gesture guide"
        }
    }

    var group: String {
        switch self {
        case .modes: return "Modes"
        case .home, .pass, .passLater, .where, .xray, .node, .today, .leash, .mem, .memEdit: return "Agent home"
        case .msApprove, .msChoose, .msPerson, .msError, .msRevoked, .msRun, .msDone, .msSched, .detail: return "Missions pane"
        case .lock, .intro, .help: return "Outside the app"
        }
    }

    static func of(_ key: String?) -> AgScene? { allCases.first { $0.key == key } }
}
