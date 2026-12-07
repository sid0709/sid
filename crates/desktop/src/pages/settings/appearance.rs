use browser_core::BookmarkBar;

use super::{PageSnapshot, controls::*};

pub(super) fn appearance(snap: &PageSnapshot) -> String {
    [
        super::theme::card_for(snap),
        web_dark(snap),
        toolbar(snap),
        layout(snap),
        super::display::page(snap),
    ]
    .concat()
}

/// Pages that have no dark style of their own, drawn dark.
fn web_dark(snap: &PageSnapshot) -> String {
    card(&row(
        "Dark mode for web pages",
        "Draws pages that have no dark style of their own in dark colors, in every tab. Some pictures and pages can look off; turn it off if one does.",
        &switch(
            "force-dark",
            "appearance",
            "Dark mode for web pages",
            snap.preferences.web.force_dark,
        ),
    ))
}

fn toolbar(snap: &PageSnapshot) -> String {
    card(
        &[
            row(
                "Customize your toolbar",
                "The buttons the toolbar shows besides back, forward and reload.",
                "",
            ),
            row(
                "Home",
                "The same as Show home button, below.",
                &switch("home-button", "appearance", "Home", snap.show_home_button),
            ),
            row(
                "Downloads",
                "Always in the toolbar. When off, it shows during a download and for a day afterward.",
                &switch(
                    "download-button",
                    "appearance",
                    "Downloads",
                    snap.show_download_button,
                ),
            ),
            toolbar_buttons(snap),
        ]
        .concat(),
    )
}

/// The other buttons a person can add to the toolbar or take away.
fn toolbar_buttons(snap: &PageSnapshot) -> String {
    let buttons = &snap.preferences.toolbar;
    [
        (
            "toolbar-forward",
            "Forward",
            "Next to Back.",
            buttons.forward,
        ),
        (
            "toolbar-bookmarks",
            "Bookmarks",
            "Opens the bookmarks.",
            buttons.bookmarks,
        ),
        (
            "toolbar-history",
            "History",
            "Opens the history.",
            buttons.history,
        ),
        (
            "toolbar-reading-list",
            "Reading list",
            "Opens the reading list.",
            buttons.reading_list,
        ),
        ("toolbar-share", "Share", "Shares the page.", buttons.share),
        (
            "toolbar-extensions",
            "Extensions",
            "The extensions menu.",
            buttons.extensions,
        ),
        (
            "toolbar-shields",
            "Ad and tracker blocking",
            "The shield that shows and changes blocking on the site.",
            buttons.shields,
        ),
        (
            "toolbar-agent",
            "Agent",
            "When off, the agent stays in the menu and its shortcut.",
            buttons.agent,
        ),
    ]
    .into_iter()
    .map(|(key, label, detail, enabled)| {
        row(label, detail, &switch(key, "appearance", label, enabled))
    })
    .collect()
}

fn layout(snap: &PageSnapshot) -> String {
    let bookmarks = match snap.bookmark_bar {
        BookmarkBar::Always => "always",
        BookmarkBar::StartPage => "start",
        BookmarkBar::Hidden => "hidden",
    };
    let sidebar = if snap.horizontal_tabs {
        String::new()
    } else {
        row(
            "Show the sidebar",
            "",
            &switch(
                "show-tabs",
                "appearance",
                "Show the sidebar",
                !snap.hide_tabs,
            ),
        )
    };
    card(
        &[
            row(
                "Tabs",
                "",
                &segment(
                    "horizontal-tabs",
                    "appearance",
                    "Tabs",
                    &[("off", "In a sidebar"), ("on", "Across the top")],
                    on(snap.horizontal_tabs),
                    false,
                ),
            ),
            home(snap),
            row(
                "Bookmarks bar",
                "Saved pages under the toolbar.",
                &popup(
                    "bookmark-bar",
                    "appearance",
                    "Bookmarks bar",
                    &[
                        ("always", "Always show"),
                        ("start", "Only show on Start Page"),
                        ("hidden", "Always hide"),
                    ],
                    bookmarks,
                ),
            ),
            sidebar,
            row(
                "Side panel position",
                "Where the agent panel opens, beside the page.",
                &popup(
                    "agent-panel-left",
                    "appearance",
                    "Side panel position",
                    &[("on", "Left"), ("off", "Right")],
                    on(snap.agent_panel_left),
                ),
            ),
            row("Tab hover preview card", "", ""),
            row(
                "Show tab preview images",
                "A picture of the page as you last saw it.",
                &switch("preview-images", "appearance", "Show tab preview images", snap.preferences.tab_previews.images),
            ),
            row(
                "Show tab memory usage",
                "The memory reported by Chromium’s Task Manager. The card always shows usage over 800 MB.",
                &switch("preview-memory", "appearance", "Show tab memory usage", snap.preferences.tab_previews.memory),
            ),
            row(
                "Always show full addresses",
                "Show the whole URL in the toolbar.",
                &switch(
                    "full-urls",
                    "appearance",
                    "Always show full addresses",
                    snap.show_full_urls,
                ),
            ),
        ]
        .concat(),
    )
}

fn home(snap: &PageSnapshot) -> String {
    let url = &snap.preferences.home_url;
    let detail = if !snap.show_home_button {
        Text::Words("Disabled")
    } else if url.is_empty() {
        Text::Words("Start Page")
    } else {
        data(url)
    };
    let mut rows = row(
        "Show home button",
        detail,
        &switch(
            "home-button",
            "appearance",
            "Show home button",
            snap.show_home_button,
        ),
    );
    if snap.show_home_button {
        rows.push_str(&row(
            "Home page",
            "Use the Start Page or enter a custom web address.",
            &format!(
                r#"<div class="form-controls">{}{}</div>"#,
                form(
                    "home-url",
                    "appearance",
                    &input(
                        "value",
                        "Home page address",
                        url,
                        "Enter custom web address"
                    ),
                    "Save",
                ),
                if url.is_empty() {
                    String::new()
                } else {
                    submit("home-url", "", "appearance", "Use Start Page")
                },
            ),
        ));
    }
    rows
}
