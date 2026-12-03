use std::fmt::Write as _;

use browser_core::{BookmarkBar, InternalUrl, SearchEngine, SiteRule};

use super::{PageSnapshot, frame::esc};

const GROUPS: &[(&str, &[Entry])] = &[
    (
        "You",
        &[
            Entry("agent", "You and the Agent", "bolt"),
            Entry("profiles", "Profiles", "person"),
            Entry("memory", "Memory Vault", "document"),
            Entry("sign-in", "Sign-in", "key"),
            Entry("autofill", "Payment Methods and Addresses", "document"),
        ],
    ),
    (
        "Sid at work",
        &[
            Entry("connected-apps", "Connected Apps", "link"),
            Entry("plugins", "Plugins & MCPs", "extension"),
            Entry("command-line", "Command Line", "controls"),
            Entry("lasso", "Lasso", "compose"),
            Entry("diary", "Diary", "document"),
        ],
    ),
    (
        "Browsing",
        &[
            Entry("appearance", "Appearance", "theme"),
            Entry("search", "Search Engine", "search"),
            Entry("defaultBrowser", "Default Browser", "globe"),
            Entry("onStartup", "On Startup", "reload"),
            Entry("start-page", "Start Page and Tabs", "home"),
        ],
    ),
    (
        "Privacy",
        &[
            Entry("privacy", "Privacy and Security", "shield"),
            Entry("content", "Site Settings", "controls"),
        ],
    ),
    (
        "System",
        &[
            Entry("performance", "Performance", "bolt"),
            Entry("downloads", "Downloads", "download-circle"),
            Entry("languages", "Languages", "globe"),
            Entry("accessibility", "Accessibility", "person"),
            Entry("system", "System", "gear"),
            Entry("reset", "Reset Settings", "reload"),
        ],
    ),
    (
        "More",
        &[
            Entry("sid://extensions", "Extensions", "extension"),
            Entry("help", "About Sid", "info"),
        ],
    ),
];

struct Entry(&'static str, &'static str, &'static str);

pub(super) fn page(url: &InternalUrl, snap: &PageSnapshot) -> (String, i32) {
    let path = match url.path.as_str() {
        "" | "content/all" | "site-settings" => "content",
        "people" => "profiles",
        "searchEngines" => "search",
        "clearBrowserData" => "privacy",
        "fonts" => "accessibility",
        "passwords" | "payments" | "addresses" => "autofill",
        "resetProfileSettings" => "reset",
        path => path.split('/').next().unwrap_or(path),
    };
    let mut nav = format!(
        r#"<div class="brand"><span class="badge">{}</span><strong>Settings</strong></div>"#,
        icon("gear", 19)
    );
    let mut pages = String::new();
    let mut title = "Settings";
    let mut found = false;
    for (group, entries) in GROUPS {
        write!(nav, r#"<div class="group">{group}</div>"#).unwrap();
        for Entry(id, label, glyph) in *entries {
            let current = *id == path;
            let href = if id.starts_with("sid:") {
                id.to_string()
            } else {
                format!("sid://settings/{id}")
            };
            write!(
                nav,
                r#"<a class="item" href="{href}" {}>{}<span>{}</span></a>"#,
                if current {
                    r#"aria-current="page""#
                } else {
                    ""
                },
                icon(glyph, 15),
                esc(label)
            )
            .unwrap();
            if id.starts_with("sid:") {
                continue;
            }
            if current {
                found = true;
                title = label;
            }
            let (description, body) = section(id, url, snap);
            write!(pages,
                r#"<article class="panel" data-page="{id}" data-title="{}" {}><div class="intro"><span class="badge">{}</span><div><h1>{}</h1><p>{}</p></div></div>{body}</article>"#,
                esc(label), if current { "" } else { "hidden" }, icon(glyph, 23),
                esc(label), esc(description)).unwrap();
        }
    }
    if !found {
        pages.push_str(r#"<article class="panel"><div class="intro"><div><h1>Setting unavailable</h1><p><a href="sid://settings">Open Settings</a></p></div></div></article>"#);
    }
    let query = url::form_urlencoded::parse(url.query.as_bytes())
        .find(|(key, _)| key == "q")
        .map(|(_, value)| value)
        .unwrap_or_default();
    let theme = if snap.light { "light" } else { "dark" };
    let css = include_str!("settings.css");
    let accent = snap.accent.map_or_else(String::new, |color| {
        format!(":root[data-theme] {{--accent:#{color:06x};--accent-wash:color-mix(in srgb,var(--accent) 17%,var(--bg));}}")
    });
    let script = include_str!("settings.js");
    let html = format!(
        r#"<!doctype html><html lang="en" data-theme="{theme}"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{} · Settings</title><style>{css}{accent}</style></head><body>
<div class="app"><nav class="nav" aria-label="Settings sections">{nav}</nav>
<main><label class="search">{}<input id="find" type="search" placeholder="Search settings" aria-label="Search settings" autocomplete="off" value="{}"></label>
<div class="content" id="sections">{pages}</div><div class="content" id="matches" aria-live="polite" hidden></div>
</main></div><script>{script}</script></body></html>"#,
        esc(title),
        icon("search", 16),
        esc(&query)
    );
    (html, if found { 200 } else { 404 })
}

fn section(id: &str, url: &InternalUrl, snap: &PageSnapshot) -> (&'static str, String) {
    match id {
        "content" => (
            "What sites may do, and the devices they may use.",
            site_settings(url, snap),
        ),
        "appearance" => (
            "How Sid looks: its theme, its tabs and its type.",
            appearance(snap),
        ),
        "search" => ("Where what you type in the address goes.", search(snap)),
        "agent" => (
            "How Sid works for you: its key, its model and its runs.",
            agent(snap),
        ),
        "profiles" => (
            "Each profile keeps its own browsing data and choices.",
            group(
                "Current profile",
                "",
                &row(
                    &snap.profile_name,
                    &snap.profile_path,
                    &submit("profiles", "open", "profiles", "Manage profiles"),
                ),
            ),
        ),
        "start-page" => (
            "Choose what appears when you open a new tab.",
            start_page(snap),
        ),
        "privacy" => (
            "Manage your browsing history and what websites are allowed to do.",
            group(
                "Browsing data",
                "",
                &format!(
                    "{}{}{}",
                    row_link(
                        "History",
                        &format!("{} pages in this profile", snap.history.len()),
                        "sid://history"
                    ),
                    row_link(
                        "Clear history",
                        "Choose whether to remove remembered pages.",
                        "sid://history/clear"
                    ),
                    row_link(
                        "Site Settings",
                        "Manage permissions and site exceptions.",
                        "sid://settings/content"
                    ),
                ),
            ),
        ),
        "defaultBrowser" => (
            "Choose which browser opens links from other apps.",
            group(
                "System default",
                "",
                &row(
                    "Default web browser",
                    "Choose Sid in your operating system’s default-browser settings.",
                    "",
                ),
            ),
        ),
        "onStartup" => (
            "Choose what Sid opens when you launch this profile.",
            group(
                "On startup",
                "",
                &row(
                    "When Sid opens",
                    "Choose whether to restore the previous session.",
                    &segment(
                        "restore-session",
                        "onStartup",
                        "When Sid opens",
                        &[
                            ("off", "Open the start page"),
                            ("on", "Continue where you left off"),
                        ],
                        on(snap.restore_session),
                        snap.guest,
                    ),
                ),
            ),
        ),
        "performance" => (
            "Inspect the browser and the graphics engine.",
            group(
                "Diagnostics",
                "",
                &format!(
                    "{}{}",
                    row_link(
                        "Tab lifecycle",
                        "See the availability of Chromium tab diagnostics.",
                        "sid://discards"
                    ),
                    row_link("Graphics", "View rendering information.", "sid://gpu"),
                ),
            ),
        ),
        "downloads" => (
            "Find files you've saved from the web.",
            group(
                "Downloads",
                "",
                &row_link(
                    "Open downloads",
                    "See the downloads page.",
                    "sid://downloads",
                ),
            ),
        ),
        "languages" => (
            "Language choices for the browser and websites.",
            group(
                "Language",
                "",
                &row(
                    "Browser language",
                    "Sid follows the operating system’s language.",
                    "",
                ),
            ),
        ),
        "accessibility" => (
            "Adjust how you read and navigate the browser.",
            group(
                "Display",
                "",
                &row_link(
                    "Appearance",
                    "Change the theme, address display and tab layout.",
                    "sid://settings/appearance",
                ),
            ),
        ),
        "system" => (
            "Inspect the engine and current profile.",
            group(
                "Diagnostics",
                "",
                &format!(
                    "{}{}{}",
                    row_link(
                        "System information",
                        "See details for this build and profile.",
                        "sid://system"
                    ),
                    row_link(
                        "Sandbox",
                        "View information about process isolation.",
                        "sid://sandbox"
                    ),
                    row_link("Graphics", "View rendering information.", "sid://gpu"),
                ),
            ),
        ),
        "reset" => (
            "Restore Sid's browser preferences to their defaults.",
            group(
                "Reset browser preferences",
                "",
                &row(
                    "Reset settings",
                    "Restore appearance, search, startup and site settings. Bookmarks and history are kept.",
                    &submit("reset", "confirm", "reset", "Restore defaults"),
                ),
            ),
        ),
        "help" => (
            "Version, components, and open-source notices.",
            group(
                "About Sid",
                "",
                &format!(
                    "{}{}{}{}",
                    row_link(
                        "Version",
                        "Sid, Chromium, CEF, and operating system details.",
                        "sid://version"
                    ),
                    row_link(
                        "Components",
                        "The browser engine and other components.",
                        "sid://components"
                    ),
                    row_link("Open-source notices", "", "sid://credits"),
                    row_link(
                        "All built-in pages",
                        "Browse and search Sid’s internal addresses.",
                        "sid://about"
                    ),
                ),
            ),
        ),
        "autofill" => (
            "Manage information used in forms.",
            group(
                "Autofill",
                "",
                &row_link(
                    "Password Manager",
                    "Open password manager availability.",
                    "sid://password-manager",
                ),
            ),
        ),
        "plugins" => (
            "Manage extensions and see supported integrations.",
            group(
                "Integrations",
                "",
                &row_link(
                    "Extensions",
                    "Open the extensions page.",
                    "sid://extensions",
                ),
            ),
        ),
        "memory" => (
            "Control what Sid remembers between runs.",
            unavailable("Memory Vault"),
        ),
        "sign-in" => ("Manage your Sid identity.", unavailable("Sid account")),
        "connected-apps" => (
            "Manage applications connected to Sid.",
            unavailable("Connected apps"),
        ),
        "command-line" => (
            "Configure command-line integrations.",
            unavailable("Command line"),
        ),
        "lasso" => ("Configure page selection.", unavailable("Lasso")),
        "diary" => ("Manage saved activity.", unavailable("Diary")),
        _ => ("", String::new()),
    }
}

fn site_settings(url: &InternalUrl, snap: &PageSnapshot) -> String {
    let initial = snap
        .profile_name
        .chars()
        .next()
        .unwrap_or('G')
        .to_uppercase()
        .to_string();
    let profile = format!(
        r#"<div class="profile"><span class="avatar">{}</span><div><strong>For the profile {}.</strong> <span class="detail">Each profile keeps its own choices.</span></div><a href="sid://settings/profiles">Profiles</a></div>"#,
        esc(&initial),
        esc(&snap.profile_name)
    );
    let devices = group(
        "Camera and microphone",
        "The default devices come from your operating system. A site can choose a device when it asks for access.",
        &format!(
            "{}{}",
            row(
                "Camera",
                "Websites ask for access when they need it.",
                &device("video", "System default")
            ),
            row(
                "Microphone",
                "Websites ask for access when they need it.",
                &device("mic", "System default")
            ),
        ),
    );
    let mut defaults = String::new();
    let allow = &[("on", "Allow"), ("off", "Don't allow")];
    for (name, action, value) in [
        ("JavaScript", "javascript", snap.site.javascript),
        ("Images", "images", snap.site.images),
        ("Pop-ups and redirects", "popups", snap.site.popups),
    ] {
        defaults.push_str(&row(
            name,
            "",
            &segment(action, "content", name, allow, on(value), snap.guest),
        ));
    }
    defaults.push_str(&row(
        "PDF documents",
        "Download saves a PDF to your download folder instead of showing it in the tab.",
        &segment(
            "pdf",
            "content",
            "PDF documents",
            &[("off", "Open in Sid"), ("on", "Download")],
            on(snap.site.download_pdf),
            false,
        ),
    ));
    let defaults = group(
        "On every page",
        "What sites may do without asking. A site with a choice of its own keeps it.",
        &defaults,
    );
    let editor = url.path == "content/site";
    let query = url::form_urlencoded::parse(url.query.as_bytes())
        .find(|(key, _)| key == "origin")
        .map(|(_, value)| value)
        .unwrap_or_default();
    let rules = if editor {
        let rule = snap
            .site
            .rules
            .get(query.as_ref())
            .cloned()
            .unwrap_or_default();
        group(
            "Site choices",
            "Use the site address and choose what this site may do.",
            &rule_editor(&query, &rule),
        )
    } else {
        let rules = if snap.site.rules.is_empty() {
            row(
                "No site exceptions",
                "Add a website to give it different permissions.",
                "",
            )
        } else {
            snap.site
                .rules
                .iter()
                .map(|(origin, rule)| {
                    let search: String = url::form_urlencoded::Serializer::new(String::new())
                        .append_pair("origin", origin)
                        .finish();
                    let mut choices = Vec::new();
                    for (label, choice) in [
                        ("JavaScript", rule.javascript),
                        ("Images", rule.images),
                        ("Pop-ups", rule.popups),
                    ] {
                        if let Some(allowed) = choice {
                            choices.push(format!(
                                "{label} {}",
                                if allowed { "allowed" } else { "blocked" }
                            ));
                        }
                    }
                    row_link(
                        origin,
                        &choices.join(" · "),
                        &format!("sid://settings/content/site?{search}"),
                    )
                })
                .collect()
        };
        format!(
            r#"<section class="section"><div class="section-head actions"><div><h2>Sites with their own choices</h2><p>A site you set apart keeps its choices over the ones above.</p></div><a class="button" href="sid://settings/content/site">{} Add a site</a></div><div class="card">{rules}</div></section>"#,
            icon("plus", 14)
        )
    };
    [profile, devices, defaults, rules].concat()
}

fn rule_editor(origin: &str, rule: &SiteRule) -> String {
    let fields: String = [
        ("JavaScript", "javascript", rule.javascript),
        ("Images", "images", rule.images),
        ("Pop-ups and redirects", "popups", rule.popups),
    ]
    .into_iter()
    .map(|(title, name, choice)| {
        format!(
            r#"<label>{title}<select name="{name}">{}{}{}</select></label>"#,
            option("default", "Use default", choice.is_none()),
            option("allow", "Allow", choice == Some(true)),
            option("block", "Don't allow", choice == Some(false)),
        )
    })
    .collect();
    let action = action("site-rule", "content");
    format!(
        r#"<form class="rule-editor" method="post" action="{action}"><!--sid-form-token-->
<label>Site address<input name="value" placeholder="example.com" value="{}" maxlength="300" required></label>
<div class="form-controls">{fields}</div><div class="form-controls"><button class="button" type="submit">Save site choices</button><a class="button muted-button" href="sid://settings/content">Cancel</a></div>
</form>"#,
        esc(origin)
    )
}

fn appearance(snap: &PageSnapshot) -> String {
    let colors = [
        ("Sid", None),
        ("Blue", Some(0x2869e9)),
        ("Teal", Some(0x087e84)),
        ("Green", Some(0x308460)),
        ("Amber", Some(0xb7720c)),
        ("Orange", Some(0xc15329)),
        ("Violet", Some(0x7856bc)),
        ("Graphite", Some(0x666672)),
    ];
    let swatches: String = colors.into_iter().map(|(name, color)| {
        let sample = color.unwrap_or(0x3d6cf5);
        let value = color.map_or_else(|| "sid".into(), |rgb| format!("{rgb:06x}"));
        format!(r#"<button class="swatch" type="submit" name="value" value="{value}" aria-pressed="{}" aria-label="{name}" title="{name}" style="--sample:#{sample:06x}"></button>"#, snap.accent == color)
    }).collect();
    let accent = action("accent", "appearance");
    let theme = group(
        "Theme",
        "",
        &format!(
            "{}{}",
            row(
                "Mode",
                "",
                &segment(
                    "theme",
                    "appearance",
                    "Mode",
                    &[("system", "System"), ("light", "Light"), ("dark", "Dark")],
                    if snap.follow_system_theme {
                        "system"
                    } else if snap.light {
                        "light"
                    } else {
                        "dark"
                    },
                    false,
                )
            ),
            format!(
                r#"<div class="row"><form class="swatches" method="post" action="{accent}" aria-label="Theme color"><!--sid-form-token-->{swatches}</form>
<form class="form-controls" method="post" action="{accent}"><!--sid-form-token--><input type="color" name="value" value="&#35;{:06x}" aria-label="Custom color"><button class="button" type="submit">Your own color</button></form></div>"#,
                snap.accent.unwrap_or(0x3d6cf5)
            ),
        ),
    );
    let bookmarks = match snap.bookmark_bar {
        BookmarkBar::Always => "always",
        BookmarkBar::StartPage => "start",
        BookmarkBar::Hidden => "hidden",
    };
    let toolbar = group(
        "Tabs and toolbar",
        "",
        &format!(
            "{}{}{}{}{}{}",
            row(
                "Tabs",
                "",
                &segment(
                    "horizontal-tabs",
                    "appearance",
                    "Tabs",
                    &[("on", "Across the top"), ("off", "In a sidebar")],
                    on(snap.horizontal_tabs),
                    false
                )
            ),
            row(
                "Customize your toolbar",
                "Buttons beside the address.",
                &format!(
                    r#"<div class="form-controls">{}{}</div>"#,
                    segment(
                        "home-button",
                        "appearance",
                        "Home button",
                        &[("on", "Home"), ("off", "Hide Home")],
                        on(snap.show_home_button),
                        false
                    ),
                    segment(
                        "download-button",
                        "appearance",
                        "Downloads button",
                        &[("on", "Downloads"), ("off", "Hide Downloads")],
                        on(snap.show_download_button),
                        false
                    ),
                )
            ),
            row(
                "Side panel position",
                "",
                &segment(
                    "agent-panel-left",
                    "appearance",
                    "Side panel position",
                    &[("on", "Left"), ("off", "Right")],
                    on(snap.agent_panel_left),
                    false
                )
            ),
            row(
                "Show the bookmarks bar",
                "",
                &segment(
                    "bookmark-bar",
                    "appearance",
                    "Show the bookmarks bar",
                    &[
                        ("always", "Always"),
                        ("start", "Start page"),
                        ("hidden", "Never")
                    ],
                    bookmarks,
                    false
                )
            ),
            row(
                "Always show full addresses",
                "Show the whole URL in the toolbar.",
                &switch(
                    "full-urls",
                    "appearance",
                    "Always show full addresses",
                    snap.show_full_urls
                )
            ),
            row(
                "Hide the tab sidebar",
                "",
                &switch(
                    "hide-tabs",
                    "appearance",
                    "Hide the tab sidebar",
                    snap.hide_tabs
                )
            ),
        ),
    );
    [theme, toolbar].concat()
}

fn search(snap: &PageSnapshot) -> String {
    let options: String = SearchEngine::ALL
        .into_iter()
        .map(|engine| option(engine.key(), engine.name(), snap.search_engine == engine))
        .collect();
    let action = action("search-engine", "search");
    let address = group(
        "Address bar",
        "",
        &row(
            "Search engine used in the address bar",
            "Sid sends searches from the address bar to this service.",
            &format!(
                r#"<form class="form-controls" method="post" action="{action}"><!--sid-form-token--><label class="menu"><select name="value" aria-label="Search engine">{options}</select>{}</label><button type="submit" class="button">Save</button></form>"#,
                icon("chevron-down", 13)
            ),
        ),
    );
    let site_search = group(
        "Site search",
        "Type a shortcut followed by your search in the address bar.",
        &format!(
            "{}{}{}",
            row_link("Tabs", "@tabs", "sid://inspect"),
            row_link("Bookmarks", "@bookmarks", "sid://bookmarks"),
            row_link("History", "@history", "sid://history"),
        ),
    );
    [address, site_search].concat()
}

fn agent(snap: &PageSnapshot) -> String {
    format!(
        "{}{}",
        group(
            "Model",
            "",
            &row(
                "Agent configuration",
                "Edit the provider, API key, and model in agent.toml.",
                &submit("agent-config", "open", "agent", "Show configuration"),
            )
        ),
        group(
            "Runs",
            "",
            &row(
                "Show the agent panel",
                "",
                &switch("agent", "agent", "Show the agent panel", snap.agent_open),
            )
        )
    )
}

fn start_page(snap: &PageSnapshot) -> String {
    let swatches: String = [(0, "Amber", "#fbaf58"), (1, "Blue", "#5685fb"), (2, "Mint", "#58fb9c"), (3, "Pink", "#fb58fb")]
        .into_iter().map(|(index, label, color)| format!(
            r#"<button class="swatch" style="--sample:{color}" type="submit" name="value" value="{index}" aria-pressed="{}" aria-label="{label}"></button>"#,
            index == snap.start_color,
        )).collect();
    group(
        "Start page",
        "",
        &format!(
            "{}{}{}{}",
            row(
                "Color",
                "The mark on the start page.",
                &format!(
                    r#"<form class="swatches" method="post" action="{}"><!--sid-form-token-->{swatches}</form>"#,
                    action("start-color", "start-page"),
                )
            ),
            row(
                "Show the clock",
                "",
                &switch(
                    "start-clock",
                    "start-page",
                    "Show the clock",
                    snap.start_clock
                )
            ),
            row(
                "Show the date and greeting",
                "",
                &switch(
                    "start-greeting",
                    "start-page",
                    "Show the date and greeting",
                    snap.start_greeting
                )
            ),
            row(
                "Show shortcuts",
                "",
                &switch(
                    "start-shortcuts",
                    "start-page",
                    "Show shortcuts",
                    snap.start_shortcuts
                )
            ),
        ),
    )
}

fn unavailable(title: &str) -> String {
    group(title, "", &row("Unavailable in this build", "", ""))
}

fn icon(name: &str, size: u8) -> String {
    crate::icons::web_icon(name, size)
}

fn group(title: &str, detail: &str, rows: &str) -> String {
    let description = if detail.is_empty() {
        String::new()
    } else {
        format!("<p>{}</p>", esc(detail))
    };
    format!(
        r#"<section class="section"><div class="section-head"><h2>{}</h2>{description}</div><div class="card">{rows}</div></section>"#,
        esc(title)
    )
}

fn description(title: &str, detail: &str) -> String {
    let detail = if detail.is_empty() {
        String::new()
    } else {
        format!(r#"<span class="detail">{}</span>"#, esc(detail))
    };
    format!("<div><strong>{}</strong>{detail}</div>", esc(title))
}

fn row(title: &str, detail: &str, control: &str) -> String {
    format!(
        r#"<div class="row">{}{control}</div>"#,
        description(title, detail)
    )
}

fn row_link(title: &str, detail: &str, href: &str) -> String {
    format!(
        r#"<a class="row row-link" href="{}">{}<span class="link-arrow">{}</span></a>"#,
        esc(href),
        description(title, detail),
        icon("chevron-right", 14)
    )
}

fn device(name: &str, label: &str) -> String {
    format!(
        r#"<span class="menu">{}{}</span>"#,
        icon(name, 14),
        esc(label)
    )
}

fn action(key: &str, back: &str) -> String {
    format!("sid://settings/apply/{key}?back={back}")
}

fn on(enabled: bool) -> &'static str {
    if enabled { "on" } else { "off" }
}

fn switch(key: &str, back: &str, label: &str, enabled: bool) -> String {
    format!(
        r#"<form class="inline-form" method="post" action="{}"><!--sid-form-token--><button class="switch" role="switch" type="submit" name="value" value="{}" aria-label="{}" aria-checked="{enabled}"></button></form>"#,
        action(key, back),
        on(!enabled),
        esc(label),
    )
}

fn submit(key: &str, value: &str, back: &str, label: &str) -> String {
    format!(
        r#"<form class="inline-form" method="post" action="{}"><!--sid-form-token--><button class="button" type="submit" name="value" value="{value}">{}</button></form>"#,
        action(key, back),
        esc(label),
    )
}

fn option(value: &str, label: &str, selected: bool) -> String {
    format!(
        r#"<option value="{value}" {}>{}</option>"#,
        if selected { "selected" } else { "" },
        esc(label)
    )
}

fn segment(
    key: &str,
    back: &str,
    name: &str,
    choices: &[(&str, &str)],
    selected: &str,
    disabled: bool,
) -> String {
    let buttons: String = choices.iter().map(|(value, label)| format!(
        r#"<button type="submit" name="value" value="{value}" aria-pressed="{}" {}>{}</button>"#,
        selected == *value, if disabled { "disabled" } else { "" }, esc(label),
    )).collect();
    format!(
        r#"<form class="segment" aria-label="{}" method="post" action="{}"><!--sid-form-token-->{buttons}</form>"#,
        esc(name),
        action(key, back)
    )
}
