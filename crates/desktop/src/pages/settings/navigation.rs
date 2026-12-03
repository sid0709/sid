use std::fmt::Write as _;

use super::{controls::icon, esc};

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

pub(super) fn navigation(path: &str) -> (String, Option<(&'static str, &'static str)>) {
    let mut nav = format!(
        r#"<div class="brand"><span class="badge">{}</span><strong>Settings</strong></div>"#,
        icon("gear", 17)
    );
    let mut current = None;
    for (group, entries) in GROUPS {
        write!(nav, r#"<div class="group">{group}</div>"#).unwrap();
        for Entry(id, label, glyph) in *entries {
            let href = if id.starts_with("sid:") {
                id.to_string()
            } else {
                format!("sid://settings/{id}")
            };
            let active = if *id == path {
                current = Some((*label, *glyph));
                r#"aria-current="page""#
            } else {
                ""
            };
            write!(
                nav,
                r#"<a class="item" href="{href}" {active} data-terms="{}">{}<span>{}</span></a>"#,
                esc(terms(id)),
                icon(glyph, 15),
                esc(label)
            )
            .unwrap();
        }
    }
    (nav, current)
}

fn terms(id: &str) -> &'static str {
    match id {
        "agent" => "model planner summaries API key openrouter openai runs agent panel",
        "profiles" => "people accounts switch add rename remove person manage window guest",
        "memory" => "vault notes preferences form details remember",
        "sign-in" => "signin login password accounts credentials",
        "autofill" => "credit debit card address shipping billing fill forms",
        "connected-apps" => "accounts login email calendar integrations",
        "plugins" => "plugin extensions MCP skills tool",
        "command-line" => "command terminal CLI shell launch",
        "lasso" => "circle selection shortcut highlight",
        "diary" => "agent journal elapsed time log history runs",
        "appearance" => {
            "theme color tint system dark light font size minimum zoom typeface serif sans monospace layout tabs toolbar home button bookmarks bar side panel full URLs"
        }
        "search" => {
            "Google DuckDuckGo Bing Kagi search default engine address bar site keyword shortcut tabs bookmarks history"
        }
        "defaultBrowser" => "make default system links",
        "onStartup" => {
            "new startup session restore continue where you left off specific pages current warn quit"
        }
        "start-page" => "clock date greeting links new tab shortcuts rows reset",
        "privacy" => {
            "clear browsing data cookies cache history downloads do not track cross site permissions"
        }
        "content" => {
            "permissions camera microphone location notifications clipboard javascript images popups pdf zoom sound storage local fonts downloads automatic window management site exceptions"
        }
        "performance" => "preload speed diagnostics graphics tabs",
        "downloads" => "location folder save ask finished reveal default history",
        "languages" => "language translation english spelling check website locale",
        "accessibility" => "caret text cursor keyboard zoom font",
        "system" => "network proxy folders graphics hardware sandbox diagnostics",
        "reset" => "reset restore defaults",
        "sid://extensions" => "extensions add-ons",
        "help" => "version build chromium CEF license open source",
        _ => "",
    }
}
