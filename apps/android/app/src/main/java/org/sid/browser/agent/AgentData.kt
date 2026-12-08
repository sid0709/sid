package org.sid.browser.agent

/*
 * Demo data for the agent screens. It mirrors the seed of the design prototype, so a screen here and the same screen
 * there read alike. Nothing is loaded from the core: this is the fixed picture the UI is built on.
 * The copy is English, inline for now; it moves into strings_agent.xml (en and ko) when the screens get their logic.
 */
internal object AgData {
    const val PERSON = "Alex"
    const val PERSON_FULL = "Alex Kim"
    const val EMAIL = "alex@example.com"

    val nodes = listOf(
        AgNode("mail", NodeKind.App, "Mail", "mail", .13f, .15f, true, 1, "Reads your inbox and drafts replies.", listOf("Found the club sign-up deadline email", "Sorted 12 receipt emails")),
        AgNode("cal", NodeKind.App, "Calendar", "cal", .87f, .15f, true, 1, "Reads your events and sets reminders.", listOf("Read today's 3 events", "Added a deadline reminder")),
        AgNode("note", NodeKind.App, "Notes", "note", .93f, .55f, true, 2, "Saves results as notes.", listOf("Saved a shopping list")),
        AgNode("map", NodeKind.App, "Maps", "pin", .28f, .78f, false, 0, "Tells you about nearby places and distances.", emptyList()),
        AgNode("drive", NodeKind.App, "Drive", "cloud", .90f, .80f, false, 0, "Finds and reads your files.", emptyList()),
        AgNode("form", NodeKind.Skill, "Forms", "file", .31f, .31f, true, 1, "Recognizes form fields and fills them with your details. Always asks before submitting.", listOf("One Plate Club sign-up form")),
        AgNode("sum", NodeKind.Skill, "Summary", "reader", .69f, .31f, true, 0, "Boils a long article down to 3 lines and cites the source.", listOf("3-line summary of a Dawn News article")),
        AgNode("pick", NodeKind.Skill, "Compare", "scale", .72f, .70f, true, 0, "Gathers options and compares them against what you asked. You make the choice.", listOf("3 dinner options")),
        AgNode("web", NodeKind.Web, "Web", "globe", .12f, .57f, true, 1, "Opens, reads and taps sites in agent-only tabs. Your own tabs stay untouched.", listOf("club.example", "recipes.example")),
        AgNode("mem", NodeKind.Mem, "Memory", "net", .5f, .79f, true, 1, "", emptyList()),
    )

    val mems = listOf(
        Mem("id", "Name · email", "$PERSON_FULL · $EMAIL", "You told me when you joined a club", 2),
        Mem("spice", "Doesn't like spicy food much", "", "Learned while choosing recipes", 5),
        Mem("quick", "Weeknight dinners under 20 min", "", "Learned from recent dinner picks", 3),
        Mem("area", "Lives near Mapo-gu, Seoul", "", "Taken from the Maps connection", 1),
        Mem("brief", "Likes a 3-line summary first", "", "Learned from your summary requests", 4),
    )

    val today = listOf(
        TodayItem("brief", "08:30", "Morning brief", "Sid sent a 3-line summary of Dawn News", "Repeat", bySid = true, done = true),
        TodayItem("club", "16:00", "Join One Plate Club", "Closes today 18:00 · found in your mail", "Mail", mission = "club"),
        TodayItem("dinner", "17:30", "Pick tonight's dinner", "You decide at this time on weekdays", "Memory", mission = "dinner"),
        TodayItem("read", "20:00", "Dawn News “private mode” article", "In your reading list · 3-line summary", "Reading list", mission = "news"),
        TodayItem("tmr", "Tomorrow 08:30", "Dawn News brief before work", "Sid does it every morning", "Repeat", bySid = true, auto = true, autoOn = true),
    )

    val sched = listOf(
        Sched("s1", "Dawn News brief before work", "Every day 08:30", false, Dev.Cloud, true, "Tomorrow 08:30", "Today 08:30 · summarized 3 articles in 3 lines each"),
        Sched("s2", "Watch One Plate Club for open seats", "When a seat opens", true, Dev.Cloud, true, "Checks once a day", "Today 09:00 · 3 seats left"),
    )

    val hist = listOf(
        Hist("h1", "Dawn News morning brief", "Today 08:30", "Summarized 3 articles in 3 lines each", null),
        Hist("h2", "Sort receipt emails", "Yesterday 21:40", "Moved 12 emails to the “Receipts” label", "Put the label back as it was"),
    )

    // ---- the routes (stops) of each mission

    val clubPhases = listOf(Phase("Open", 0, 2), Phase("Fill in", 3, 5), Phase("Confirm", 6, 6, 'g'), Phase("Submit", 7, 7, 'l'), Phase("Done", 8, 8))
    val newsPhases = listOf(Phase("Open", 0, 0), Phase("Find", 1, 2), Phase("Read", 3, 3), Phase("Sum up", 4, 4))
    val dinnerPhases = listOf(Phase("Open", 0, 0), Phase("Options", 1, 2), Phase("Choose", 3, 3, 'g'), Phase("Shop", 4, 6), Phase("Done", 7, 7))
    val recipePhases = listOf(Phase("Find", 0, 0), Phase("Tick", 1, 1), Phase("Done", 2, 2))

    val clubSteps = listOf("Open the club page", "Find the sign-up link", "Open the form", "Type your name", "Type your email", "Pick the party size", "Ask you before submitting", "Tick consent and submit", "Check the confirmation")
    val newsSteps = listOf("Open Dawn News", "Find the private-mode article in the list", "Open the article", "Read the article", "Summarize in 3 lines")
    val dinnerSteps = listOf("Open the recipe site", "Browse recipes", "Compare with your answers", "Let you choose", "Open your pick", "Find the ingredient list", "Tick ingredients one by one", "Write up the shopping list")
    val recipeSteps = listOf("Find the ingredient list", "Tick ingredients one by one", "Write up the shopping list")

    const val CLUB_TITLE = "Join One Plate Club"
    const val NEWS_TITLE = "Summarize Dawn News's private-mode article"
    const val DINNER_TITLE = "Pick tonight's dinner and make a shopping list"
    const val RECIPE_TITLE = "Check ingredients and make a shopping list"

    // ---- plans

    fun clubPass(whenK: When = When.Now, where: Dev = Dev.Phone) = PassSpec(
        "club", CLUB_TITLE, "Can fill in the form · asks before submitting", clubPhases, "club.example", listOf("Name · email"), 1, true, "~2 min", whenK = whenK, where = where,
    )

    fun newsPass(whenK: When = When.Now, where: Dev = Dev.Phone) = PassSpec(
        "news", NEWS_TITLE, "Reads only", newsPhases, "news.example", listOf("Summary first"), 0, false, "~1 min", whenK = whenK, where = where,
    )

    fun dinnerPass(params: String = "2 people · under 15 min") = PassSpec(
        "dinner", DINNER_TITLE, "Compares options · you choose", dinnerPhases, "recipes.example",
        listOf("Mild food", "Under 20 min"), 1, false, "~1 min", params = params,
    )

    // ---- missions

    fun approve() = Mission(
        "fx-approve", CLUB_TITLE, MState.Needs, clubSteps, 6, clubPhases, listOf("club.example"), listOf("web", "form", "mem:id"), key = "club",
        confirm = Confirm(
            "Submit like this?", "Submitting can't be undone.", "club.example",
            listOf("Name" to PERSON_FULL, "Email" to EMAIL, "Party size" to "2 people"),
            listOf("Ticks the privacy-consent box", "Submits the form"),
            "Submit", listOf("Edit details" to false, "Cancel" to true),
        ),
    )

    fun choose(): Mission {
        val opts = listOf(
            Opt(
                "tomato-egg", "Tomato & egg stir-fry", 12, listOf("15 min", "2 servings", "Easy"), "Matches what you asked", 0,
                listOf(Why(1, "15 min fits “under 15 min”"), Why(1, "2 servings suits 2 people"), Why(0, "Weeknights under 20 min → 15 min is fine"), Why(2, "Easy · 6 ingredients")), true, "Sid's pick",
            ),
            Opt(
                "cucumber", "Tangy cucumber salad", 130, listOf("10 min", "2 servings", "Easy"), "Matches what you asked", 0,
                listOf(Why(1, "10 min fits “under 15 min”"), Why(1, "2 servings suits 2 people"), Why(0, "Doesn't like spicy food → use less chili"), Why(2, "A side dish · goes well with rice")), false, "",
            ),
            Opt(
                "soy-egg-rice", "Soy sauce egg rice", 42, listOf("8 min", "1 serving", "Very easy"), "Close to what you asked", 1,
                listOf(Why(1, "8 min fits “under 15 min”"), Why(1, "1 serving means making it twice for 2 people", neg = true), Why(0, "Weeknights under 20 min → quick to finish"), Why(2, "Very easy · 5 ingredients")), false, "",
            ),
        )
        return Mission(
            "fx-choose", DINNER_TITLE, MState.Needs, dinnerSteps, 3, dinnerPhases, listOf("recipes.example"), listOf("web", "pick", "mem:spice", "mem:quick"), key = "dinner",
            options = opts, optBody = "Compared 3 options for 2 people, under 15 minutes. Please choose one yourself.",
        )
    }

    fun blocked(kind: ErrKind): Mission = when (kind) {
        ErrKind.Login -> Mission(
            "fx-login", CLUB_TITLE, MState.Blocked, clubSteps, 1, clubPhases, listOf("club.example"), listOf("web", "form"), key = "club",
            err = ErrInfo(ErrKind.Login, "Login needed", "club.example asks you to sign in. Sid never types passwords. Sign in on your tab, then let Sid continue.", "Everything done so far is left as it was", "Sign in on the tab"),
        )
        ErrKind.Site, ErrKind.Net -> Mission(
            "fx-site", CLUB_TITLE, MState.Error, clubSteps, 2, clubPhases, listOf("club.example"), listOf("web", "form"), key = "club",
            err = ErrInfo(ErrKind.Site, "The site seems to have changed", "Couldn't find the “Sign up” button. The page layout may have changed.", "Nothing was submitted and the typed text was cleared", "Try again"),
        )
        ErrKind.Perm -> Mission(
            "fx-perm", "Sort receipt emails", MState.Blocked,
            listOf("Open the inbox", "Find receipt emails", "Create a label", "Moving 7 of 12", "Move the rest", "Wrap up"), 3,
            listOf(Phase("Open", 0, 0), Phase("Find", 1, 1), Phase("Sort", 2, 4), Phase("Wrap up", 5, 5)), listOf("mail"), listOf("mail", "sum"), key = "news",
            err = ErrInfo(ErrKind.Perm, "Stopped: permission changed", "Mail was disconnected, so “Sort receipt emails” can't continue.", "Moved 7 of 12 emails · you can undo it now", "Reconnect Mail", node = "mail"),
        )
    }

    fun running() = listOf(
        Mission("fx-run1", CLUB_TITLE, MState.Running, clubSteps, 4, clubPhases, listOf("club.example"), listOf("web", "form", "mem:id"), device = Dev.Mac, key = "club"),
        Mission("fx-run2", NEWS_TITLE, MState.Paused, newsSteps, 2, newsPhases, listOf("news.example"), listOf("web", "sum"), note = "Go to the next step?", stepWait = true, key = "news"),
        Mission("fx-run3", RECIPE_TITLE, MState.Queued, recipeSteps, 0, recipePhases, listOf("recipes.example"), listOf("web", "pick"), device = Dev.Cloud, queueNote = "Another mission is using recipes.example", key = "recipe"),
    )

    fun finished() = listOf(
        Mission(
            "fx-done1", CLUB_TITLE, MState.Done, clubSteps, 9, clubPhases, listOf("club.example"), listOf("web", "form", "mem:id"), ago = "9 min ago", key = "club",
            res = Res.Rows("You're signed up", listOf("Confirmation no." to "SAMPLE-0042", "Name" to PERSON_FULL, "Party size" to "2 people")),
        ),
        Mission(
            "fx-done2", NEWS_TITLE, MState.Done, newsSteps, 5, newsPhases, listOf("news.example"), listOf("web", "sum"), ago = "3 min ago", key = "news",
            res = Res.Summary(
                listOf("A private tab doesn't keep history or cookies.", "The sites you visit and your network can still see you.", "Downloaded files and bookmarks stay."),
                "What private mode protects and what it doesn't",
            ),
        ),
        Mission(
            "fx-done3", DINNER_TITLE, MState.Done, dinnerSteps, 8, dinnerPhases, listOf("recipes.example"), listOf("web", "pick", "mem:spice", "mem:quick"), ago = "50 min ago", key = "dinner",
            res = Res.Items("Shopping list · Tomato & egg stir-fry", listOf("2 tomatoes", "3 eggs", "1 green onion", "A pinch of salt", "1 tbsp cooking oil", "1/2 tsp sugar")),
        ),
    )

    /** The mission the detail sheet shows. */
    fun detail(): Mission = finished()[0]

    const val MAC_NOTE = "3/9 · typing · your phone gets a note if it needs you"
}

/** The cards of the Sid pane for each scene that shows it. */
internal fun threadFor(scene: Scene): List<Th> {
    val hello = Th.Hello(3, listOf("Join One Plate Club", "Pick tonight's dinner", "“Private mode” article"))
    return when (scene) {
        Scene.Pass -> listOf(hello, Th.User("Sign me up for One Plate Club"), Th.Pass(AgData.clubPass()))
        Scene.PassLater, Scene.Where -> listOf(hello, Th.User("Every morning, summarize Dawn News's private-mode article"), Th.Pass(AgData.newsPass(When.Daily, Dev.Cloud)))
        else -> listOf(hello)
    }
}
