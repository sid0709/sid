//! The list of sections of Settings, as its column on the left names them: each with its id, its
//! title, its icon, the line that says what it is for, and the words it is found by. The groups
//! are the list's; the library is the pages reached from the browser's menu, which no entry of the
//! list marks.

pub(crate) struct Entry {
    pub id: &'static str,
    pub title: &'static str,
    pub icon: &'static str,
    pub detail: &'static str,
    pub terms: &'static str,
}

impl Entry {
    pub fn href(&self) -> String {
        let id = match self.id {
            "memory" => "vault",
            "sign-in" => "signin",
            "connected-apps" => "apps",
            "command-line" => "terminal",
            "onStartup" => "startup",
            "start-page" => "tabs",
            id => id,
        };
        format!("sid://settings/{id}")
    }
}

macro_rules! entry {
    ($id:literal, $title:literal, $icon:literal, $detail:literal, $terms:literal) => {
        Entry {
            id: $id,
            title: $title,
            icon: $icon,
            detail: $detail,
            terms: $terms,
        }
    };
}

pub(crate) const GROUPS: &[(&str, &[Entry])] = &[
    (
        "You",
        &[
            entry!(
                "agent",
                "You and the Agent",
                "sparkle",
                "How Sid works for you: its key, its models and its runs.",
                "model openrouter key api runs agent panel plan subscription claude chatgpt codex"
            ),
            entry!(
                "profiles",
                "Profiles",
                "person",
                "The people who use Sid, each with their own windows, history and sign-ins.",
                "profiles people multiple switch add person import chrome edge safari bookmarks history manage window sync merge webdav export encrypted file reading list shortcuts"
            ),
            entry!(
                "account",
                "Sid Account",
                "person",
                "Connect your devices and choose what to sync.",
                "account sync devices login sign in sign out recovery end to end encryption bookmark history tabs password settings"
            ),
            entry!(
                "memory",
                "Memory Vault",
                "brain",
                "What Sid remembers of you: your instructions, preferences and facts, and your files.",
                "memory vault memories remember instructions preferences facts notes files folders import analyze memo resume résumé cv cover letter personal details name email phone address answers apply job upload attach profile profiles copy another each own"
            ),
            entry!(
                "keys",
                "Key Vault",
                "key",
                "Cards, numbers and keys Sid uses without ever reading them.",
                "key vault keys secret secrets card cards credit card payment number account identity token api key password private keychain touch id pay"
            ),
            entry!(
                "sign-in",
                "Sign-in",
                "key",
                "Saved passwords, and the accounts Sid signs in with.",
                "sign in sign-in signin log in login logins accounts continue with oauth password passwords saved keychain offer to save strong password never save"
            ),
            entry!(
                "autofill",
                "Payment Methods and Addresses",
                "card",
                "The cards and addresses Sid fills in for you.",
                "autofill payment methods payment cards credit card debit card save and fill addresses address name organization street city state region postal code zip country phone email checkout shipping billing"
            ),
        ],
    ),
    (
        "Sid at work",
        &[
            entry!(
                "connected-apps",
                "Connected Apps",
                "link",
                "Accounts Sid may use for you, such as mail and calendars.",
                "connect connected apps accounts sign in gmail google mail email calendar events github slack permissions oauth disconnect"
            ),
            entry!(
                "plugins",
                "Plugins & MCPs",
                "plug",
                "Skills that teach Sid, and the servers that give it tools.",
                "plugins plugin mcp mcps skills skill servers server tools import instructions teach protocol model context other programs assistant editor terminal command line claude cursor allow ask auto mode"
            ),
            entry!(
                "command-line",
                "Command Line",
                "terminal",
                "The sid command, for your terminal and your coding agents.",
                "command line terminal cli sid command shell zsh bash fish install path open address url new window help version other programs mcp model context protocol claude cursor ai app automation control allow approve map click fill read shot"
            ),
            entry!(
                "lasso",
                "Lasso",
                "lasso",
                "Circle anything on a page and ask Sid about it.",
                "lasso select selection circle draw ask agent shortcut shortcuts hotkey key option control command shift twice dot panel text summarize translate copy code search image"
            ),
            entry!(
                "diary",
                "Diary",
                "book",
                "What you asked Sid, day by day.",
                "diary journal log history orders asked requests summary days what i asked runs"
            ),
        ],
    ),
    (
        "Browsing",
        &[
            entry!(
                "appearance",
                "Appearance",
                "palette",
                "How Sid looks: its theme, its tabs and its type.",
                "theme tint reset to default colors dark light mode font size minimum page zoom default zoom customize fonts standard serif sans-serif fixed-width monospace typeface tabs layout sidebar top home button home page homepage toolbar customize your toolbar downloads button pin unpin bookmarks bar always show only show on start page always hide side panel position left right hover preview card tab preview images picture memory usage"
            ),
            entry!(
                "search",
                "Search Engine",
                "search",
                "Where what you type in the address goes, and the shortcuts that search one site.",
                "search engine google duckduckgo bing kagi custom address bar site search keyword tab shortcut suggestions autocomplete @tabs @bookmarks @history make default edit delete inactive shortcuts activate opensearch"
            ),
            entry!(
                "defaultBrowser",
                "Default Browser",
                "globe",
                "Whether links from other apps open in Sid.",
                "default browser make default links open mail open with system"
            ),
            entry!(
                "onStartup",
                "On Startup",
                "power",
                "What Sid opens when it starts, and how it quits.",
                "on startup open start page continue where you left off restore session windows tabs last time specific page set of pages use current pages add a new page quit warn before quitting"
            ),
            entry!(
                "start-page",
                "Start Page and Tabs",
                "home",
                "The start page, and what a new tab shows.",
                "start page greeting shortcuts agent rows new tab popup command bar search box opens startup"
            ),
            entry!(
                "webapps",
                "Web Apps",
                "globe",
                "Sites that open in a window of their own, with a shortcut on this computer.",
                "web apps app pwa install site as app standalone window launcher shortcut desktop dock start menu"
            ),
        ],
    ),
    (
        "Privacy",
        &[
            entry!(
                "privacy",
                "Privacy and Security",
                "hand",
                "Shields, browsing data, cookies and security.",
                "clear browsing data history cookies cache site data autofill form data addresses payment methods incognito shields block ads trackers adblock ad blocker easylist easyprivacy stealth screen recording screenshot capture sharing hide safe browsing dangerous sites phishing malware deceptive warning urlhaus openphish"
            ),
            entry!(
                "content",
                "Site Settings",
                "sliders",
                "What sites may do, and the devices they may use.",
                "site settings permissions camera microphone location notifications clipboard apps links protocols javascript images pop-ups popups pdf sound mute zoom autoplay block video audio"
            ),
            entry!(
                "tor",
                "Tor Window",
                "shield",
                "A private window whose traffic goes through Tor. It is not Tor Browser.",
                "tor onion anonymous anonymity private window proxy socks network download expert bundle fingerprint"
            ),
        ],
    ),
    (
        "System",
        &[
            entry!(
                "performance",
                "Performance",
                "gauge",
                "Memory, energy, and how fast pages open.",
                "performance memory saver sleep unused inactive tabs moderate balanced maximum always keep these sites active exceptions dotted circle ring energy saver battery power unplugged speed preload pages preloading extended standard prefetch tab hover preview card appearance resource limits network throttling slow 3g 4g custom processor cpu slowdown script memory heap limit javascript sleep after minutes"
            ),
            entry!(
                "downloads",
                "Downloads",
                "download",
                "Where downloads go, and what happens when they finish.",
                "download location folder ask where to save show downloads when they're done panel open certain file types automatically always open clear pause resume cancel retry dangerous keep discard"
            ),
            entry!(
                "languages",
                "Languages",
                "translate",
                "Sid's languages, translation and spell check.",
                "translate use google translate offer language always never sites site spell check spelling customize spell check dictionary learned words sid's language menus interface 한국어 accept answers in my languages korean chinese japanese spanish french english"
            ),
            entry!(
                "gestures",
                "Mouse Gestures",
                "hand",
                "Hold the right mouse button and drag to go back, forward, or open and close tabs.",
                "mouse gestures right button drag back forward new tab close tab reload swipe stroke"
            ),
            entry!(
                "accessibility",
                "Accessibility",
                "access",
                "Ways to read and move through pages more easily.",
                "accessibility caret browsing navigate pages with a text cursor f7 captions caption preferences swipe between pages trackpad voiceover zoom add accessibility features web store"
            ),
            entry!(
                "system",
                "System",
                "wrench",
                "Background apps, graphics, the proxy, and Sid's folders.",
                "chrome extensions tabs engine chromium data folder log continue running background apps closed quit last window graphics acceleration gpu hardware relaunch proxy settings network"
            ),
            entry!(
                "reset",
                "Reset Settings",
                "undo",
                "Put Sid's settings back as they were.",
                "reset restore defaults"
            ),
        ],
    ),
    (
        "More",
        &[
            entry!(
                "extensions",
                "Extensions",
                "puzzle",
                "Browser extensions installed in this profile.",
                "extensions add-ons"
            ),
            entry!(
                "help",
                "About Sid",
                "info",
                "Sid's version, and its updates.",
                "about version chromium cef user agent update updates check for updates up to date download new version release notes"
            ),
        ],
    ),
];

pub(crate) const LIBRARY: &[Entry] = &[
    entry!(
        "history",
        "History",
        "history",
        "Pages visited in this profile.",
        "browsing visits recently viewed visited clear history"
    ),
    entry!(
        "bookmarks",
        "Bookmarks",
        "bookmark",
        "Pages saved in this profile.",
        "saved favorite sites bookmarks bar folders"
    ),
    entry!(
        "collections",
        "Collections",
        "doc",
        "Pages, text and pictures kept together, each with a note.",
        "collections clips clipping boards saved notes text pictures images export markdown html csv"
    ),
    entry!(
        "annotations",
        "Highlights",
        "textformat",
        "Text you highlighted on pages, with your notes.",
        "highlights highlighter annotations notes marker color yellow green blue pink export markdown"
    ),
];
