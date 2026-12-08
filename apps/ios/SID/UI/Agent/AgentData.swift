import Foundation

// Demo data for the agent screens. It mirrors the seed of the design prototype and the Android demo, so a screen here
// and the same screen there read alike. Nothing is loaded from the core: this is the fixed picture the UI is built on.
// The copy is English, inline for now; it moves into the string tables when the screens get their logic.

private func ph(_ k: String, _ a: Int, _ b: Int, _ flag: Character = " ") -> AgPhase { AgPhase(k: k, a: a, b: b, flag: flag) }

enum AgData {
    static let person = "Alex"
    static let personFull = "Alex Kim"
    static let email = "alex@example.com"

    static let nodes: [AgNode] = [
        AgNode(id: "mail", kind: .app, name: "Mail", icon: "mail", u: 0.13, v: 0.15, on: true, perm: 1, desc: "Reads your inbox and drafts replies.", last: ["Found the club sign-up deadline email", "Sorted 12 receipt emails"]),
        AgNode(id: "cal", kind: .app, name: "Calendar", icon: "cal", u: 0.87, v: 0.15, on: true, perm: 1, desc: "Reads your events and sets reminders.", last: ["Read today's 3 events", "Added a deadline reminder"]),
        AgNode(id: "note", kind: .app, name: "Notes", icon: "note", u: 0.93, v: 0.55, on: true, perm: 2, desc: "Saves results as notes.", last: ["Saved a shopping list"]),
        AgNode(id: "map", kind: .app, name: "Maps", icon: "pin", u: 0.28, v: 0.78, on: false, perm: 0, desc: "Tells you about nearby places and distances.", last: []),
        AgNode(id: "drive", kind: .app, name: "Drive", icon: "cloud", u: 0.90, v: 0.80, on: false, perm: 0, desc: "Finds and reads your files.", last: []),
        AgNode(id: "form", kind: .skill, name: "Forms", icon: "file", u: 0.31, v: 0.31, on: true, perm: 1, desc: "Recognizes form fields and fills them with your details. Always asks before submitting.", last: ["One Plate Club sign-up form"]),
        AgNode(id: "sum", kind: .skill, name: "Summary", icon: "reader", u: 0.69, v: 0.31, on: true, perm: 0, desc: "Boils a long article down to 3 lines and cites the source.", last: ["3-line summary of a Dawn News article"]),
        AgNode(id: "pick", kind: .skill, name: "Compare", icon: "scale", u: 0.72, v: 0.70, on: true, perm: 0, desc: "Gathers options and compares them against what you asked. You make the choice.", last: ["3 dinner options"]),
        AgNode(id: "web", kind: .web, name: "Web", icon: "globe", u: 0.12, v: 0.57, on: true, perm: 1, desc: "Opens, reads and taps sites in agent-only tabs. Your own tabs stay untouched.", last: ["club.example", "recipes.example"]),
        AgNode(id: "mem", kind: .mem, name: "Memory", icon: "net", u: 0.5, v: 0.79, on: true, perm: 1, desc: "", last: []),
    ]

    static let mems: [AgMem] = [
        AgMem(id: "id", text: "Name · email", detail: "\(personFull) · \(email)", source: "You told me when you joined a club", uses: 2),
        AgMem(id: "spice", text: "Doesn't like spicy food much", detail: "", source: "Learned while choosing recipes", uses: 5),
        AgMem(id: "quick", text: "Weeknight dinners under 20 min", detail: "", source: "Learned from recent dinner picks", uses: 3),
        AgMem(id: "area", text: "Lives near Mapo-gu, Seoul", detail: "", source: "Taken from the Maps connection", uses: 1),
        AgMem(id: "brief", text: "Likes a 3-line summary first", detail: "", source: "Learned from your summary requests", uses: 4),
    ]

    static let today: [AgTodayItem] = [
        AgTodayItem(id: "brief", time: "08:30", title: "Morning brief", sub: "Sid sent a 3-line summary of Dawn News", src: "Repeat", bySid: true, done: true),
        AgTodayItem(id: "club", time: "16:00", title: "Join One Plate Club", sub: "Closes today 18:00 · found in your mail", src: "Mail", mission: "club"),
        AgTodayItem(id: "dinner", time: "17:30", title: "Pick tonight's dinner", sub: "You decide at this time on weekdays", src: "Memory", mission: "dinner"),
        AgTodayItem(id: "read", time: "20:00", title: "Dawn News “private mode” article", sub: "In your reading list · 3-line summary", src: "Reading list", mission: "news"),
        AgTodayItem(id: "tmr", time: "Tomorrow 08:30", title: "Dawn News brief before work", sub: "Sid does it every morning", src: "Repeat", bySid: true, auto: true, autoOn: true),
    ]

    static let sched: [AgSched] = [
        AgSched(id: "s1", title: "Dawn News brief before work", rule: "Every day 08:30", watch: false, where_: .cloud, on: true, next: "Tomorrow 08:30", last: "Today 08:30 · summarized 3 articles in 3 lines each"),
        AgSched(id: "s2", title: "Watch One Plate Club for open seats", rule: "When a seat opens", watch: true, where_: .cloud, on: true, next: "Checks once a day", last: "Today 09:00 · 3 seats left"),
    ]

    static let hist: [AgHist] = [
        AgHist(id: "h1", title: "Dawn News morning brief", whenText: "Today 08:30", res: "Summarized 3 articles in 3 lines each", undo: nil),
        AgHist(id: "h2", title: "Sort receipt emails", whenText: "Yesterday 21:40", res: "Moved 12 emails to the “Receipts” label", undo: "Put the label back as it was"),
    ]

    // the routes (stops) of each mission
    static let clubPhases = [ph("Open", 0, 2), ph("Fill in", 3, 5), ph("Confirm", 6, 6, "g"), ph("Submit", 7, 7, "l"), ph("Done", 8, 8)]
    static let newsPhases = [ph("Open", 0, 0), ph("Find", 1, 2), ph("Read", 3, 3), ph("Sum up", 4, 4)]
    static let dinnerPhases = [ph("Open", 0, 0), ph("Options", 1, 2), ph("Choose", 3, 3, "g"), ph("Shop", 4, 6), ph("Done", 7, 7)]
    static let recipePhases = [ph("Find", 0, 0), ph("Tick", 1, 1), ph("Done", 2, 2)]

    static let clubSteps = ["Open the club page", "Find the sign-up link", "Open the form", "Type your name", "Type your email", "Pick the party size", "Ask you before submitting", "Tick consent and submit", "Check the confirmation"]
    static let newsSteps = ["Open Dawn News", "Find the private-mode article in the list", "Open the article", "Read the article", "Summarize in 3 lines"]
    static let dinnerSteps = ["Open the recipe site", "Browse recipes", "Compare with your answers", "Let you choose", "Open your pick", "Find the ingredient list", "Tick ingredients one by one", "Write up the shopping list"]
    static let recipeSteps = ["Find the ingredient list", "Tick ingredients one by one", "Write up the shopping list"]

    static let clubTitle = "Join One Plate Club"
    static let newsTitle = "Summarize Dawn News's private-mode article"
    static let dinnerTitle = "Pick tonight's dinner and make a shopping list"
    static let recipeTitle = "Check ingredients and make a shopping list"

    // plans
    static func clubPass(_ whenK: AgWhen = .now, _ where_: AgDev = .phone) -> AgPassSpec {
        AgPassSpec(key: "club", title: clubTitle, can: "Can fill in the form · asks before submitting", phases: clubPhases, site: "club.example", mems: ["Name · email"], gates: 1, lock: true, eta: "~2 min", whenK: whenK, where_: where_)
    }

    static func newsPass(_ whenK: AgWhen = .now, _ where_: AgDev = .phone) -> AgPassSpec {
        AgPassSpec(key: "news", title: newsTitle, can: "Reads only", phases: newsPhases, site: "news.example", mems: ["Summary first"], gates: 0, lock: false, eta: "~1 min", whenK: whenK, where_: where_)
    }

    static func dinnerPass(_ params: String = "2 people · under 15 min") -> AgPassSpec {
        AgPassSpec(key: "dinner", title: dinnerTitle, can: "Compares options · you choose", phases: dinnerPhases, site: "recipes.example", mems: ["Mild food", "Under 20 min"], gates: 1, lock: false, eta: "~1 min", params: params)
    }

    // missions
    static func approve() -> AgMission {
        AgMission(
            id: "fx-approve", title: clubTitle, state: .needs, labels: clubSteps, done: 6, phases: clubPhases, sites: ["club.example"], use: ["web", "form", "mem:id"],
            confirm: AgConfirm(
                title: "Submit like this?", body: "Submitting can't be undone.", site: "club.example",
                rows: [("Name", personFull), ("Email", email), ("Party size", "2 people")],
                notes: ["Ticks the privacy-consent box", "Submits the form"],
                primary: "Submit", others: [("Edit details", false), ("Cancel", true)]
            ),
            key: "club"
        )
    }

    static func choose() -> AgMission {
        let opts = [
            AgOpt(k: "tomato-egg", label: "Tomato & egg stir-fry", ih: 12, meta: ["15 min", "2 servings", "Easy"], fit: "Matches what you asked", fitLevel: 0,
                  why: [AgWhy(tag: 1, text: "15 min fits “under 15 min”"), AgWhy(tag: 1, text: "2 servings suits 2 people"), AgWhy(tag: 0, text: "Weeknights under 20 min → 15 min is fine"), AgWhy(tag: 2, text: "Easy · 6 ingredients")], primary: true, badge: "Sid's pick"),
            AgOpt(k: "cucumber", label: "Tangy cucumber salad", ih: 130, meta: ["10 min", "2 servings", "Easy"], fit: "Matches what you asked", fitLevel: 0,
                  why: [AgWhy(tag: 1, text: "10 min fits “under 15 min”"), AgWhy(tag: 1, text: "2 servings suits 2 people"), AgWhy(tag: 0, text: "Doesn't like spicy food → use less chili"), AgWhy(tag: 2, text: "A side dish · goes well with rice")], primary: false, badge: ""),
            AgOpt(k: "soy-egg-rice", label: "Soy sauce egg rice", ih: 42, meta: ["8 min", "1 serving", "Very easy"], fit: "Close to what you asked", fitLevel: 1,
                  why: [AgWhy(tag: 1, text: "8 min fits “under 15 min”"), AgWhy(tag: 1, text: "1 serving means making it twice for 2 people", neg: true), AgWhy(tag: 0, text: "Weeknights under 20 min → quick to finish"), AgWhy(tag: 2, text: "Very easy · 5 ingredients")], primary: false, badge: ""),
        ]
        return AgMission(
            id: "fx-choose", title: dinnerTitle, state: .needs, labels: dinnerSteps, done: 3, phases: dinnerPhases, sites: ["recipes.example"], use: ["web", "pick", "mem:spice", "mem:quick"],
            options: opts, optBody: "Compared 3 options for 2 people, under 15 minutes. Please choose one yourself.", key: "dinner"
        )
    }

    static func blocked(_ kind: AgErrKind) -> AgMission {
        switch kind {
        case .login:
            return AgMission(
                id: "fx-login", title: clubTitle, state: .blocked, labels: clubSteps, done: 1, phases: clubPhases, sites: ["club.example"], use: ["web", "form"],
                err: AgErrInfo(kind: .login, title: "Login needed", why: "club.example asks you to sign in. Sid never types passwords. Sign in on your tab, then let Sid continue.", safe: "Everything done so far is left as it was", primary: "Sign in on the tab"),
                key: "club"
            )
        case .site, .net:
            return AgMission(
                id: "fx-site", title: clubTitle, state: .error, labels: clubSteps, done: 2, phases: clubPhases, sites: ["club.example"], use: ["web", "form"],
                err: AgErrInfo(kind: .site, title: "The site seems to have changed", why: "Couldn't find the “Sign up” button. The page layout may have changed.", safe: "Nothing was submitted and the typed text was cleared", primary: "Try again"),
                key: "club"
            )
        case .perm:
            return AgMission(
                id: "fx-perm", title: "Sort receipt emails", state: .blocked,
                labels: ["Open the inbox", "Find receipt emails", "Create a label", "Moving 7 of 12", "Move the rest", "Wrap up"], done: 3,
                phases: [ph("Open", 0, 0), ph("Find", 1, 1), ph("Sort", 2, 4), ph("Wrap up", 5, 5)], sites: ["mail"], use: ["mail", "sum"],
                err: AgErrInfo(kind: .perm, title: "Stopped: permission changed", why: "Mail was disconnected, so “Sort receipt emails” can't continue.", safe: "Moved 7 of 12 emails · you can undo it now", primary: "Reconnect Mail", node: "mail"),
                key: "news"
            )
        }
    }

    static func running() -> [AgMission] {
        [
            AgMission(id: "fx-run1", title: clubTitle, state: .running, labels: clubSteps, done: 4, phases: clubPhases, sites: ["club.example"], use: ["web", "form", "mem:id"], device: .mac, key: "club"),
            AgMission(id: "fx-run2", title: newsTitle, state: .paused, labels: newsSteps, done: 2, phases: newsPhases, sites: ["news.example"], use: ["web", "sum"], note: "Go to the next step?", stepWait: true, key: "news"),
            AgMission(id: "fx-run3", title: recipeTitle, state: .queued, labels: recipeSteps, done: 0, phases: recipePhases, sites: ["recipes.example"], use: ["web", "pick"], device: .cloud, queueNote: "Another mission is using recipes.example", key: "recipe"),
        ]
    }

    static func finished() -> [AgMission] {
        [
            AgMission(
                id: "fx-done1", title: clubTitle, state: .done, labels: clubSteps, done: 9, phases: clubPhases, sites: ["club.example"], use: ["web", "form", "mem:id"],
                res: .rows(title: "You're signed up", rows: [("Confirmation no.", "SAMPLE-0042"), ("Name", personFull), ("Party size", "2 people")]), ago: "9 min ago", key: "club"
            ),
            AgMission(
                id: "fx-done2", title: newsTitle, state: .done, labels: newsSteps, done: 5, phases: newsPhases, sites: ["news.example"], use: ["web", "sum"],
                res: .summary(lines: ["A private tab doesn't keep history or cookies.", "The sites you visit and your network can still see you.", "Downloaded files and bookmarks stay."], source: "What private mode protects and what it doesn't"),
                ago: "3 min ago", key: "news"
            ),
            AgMission(
                id: "fx-done3", title: dinnerTitle, state: .done, labels: dinnerSteps, done: 8, phases: dinnerPhases, sites: ["recipes.example"], use: ["web", "pick", "mem:spice", "mem:quick"],
                res: .items(title: "Shopping list · Tomato & egg stir-fry", items: ["2 tomatoes", "3 eggs", "1 green onion", "A pinch of salt", "1 tbsp cooking oil", "1/2 tsp sugar"]),
                ago: "50 min ago", key: "dinner"
            ),
        ]
    }

    /// The mission the detail sheet shows.
    static func detail() -> AgMission { finished()[0] }

    static let macNote = "3/9 · typing · your phone gets a note if it needs you"
}

/// The cards of the Sid pane for each scene that shows it.
func threadFor(_ scene: AgScene) -> [AgTh] {
    let hello = AgTh.hello(n: 3, chips: ["Join One Plate Club", "Pick tonight's dinner", "“Private mode” article"])
    switch scene {
    case .pass: return [hello, .user("Sign me up for One Plate Club"), .pass(AgData.clubPass())]
    case .passLater, .where: return [hello, .user("Every morning, summarize Dawn News's private-mode article"), .pass(AgData.newsPass(.daily, .cloud))]
    default: return [hello]
    }
}
