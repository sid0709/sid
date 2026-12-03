use browser_core::BookmarkBar;

use super::{PageSnapshot, controls::*};

pub(super) fn appearance(snap: &PageSnapshot) -> String {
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
    let homepage = card(&row(
        "Home page",
        "Leave this blank to open the start page.",
        &form(
            "home-url",
            "appearance",
            &input(
                "value",
                "Home page address",
                &snap.preferences.home_url,
                "https://example.com",
            ),
            "Save",
        ),
    ));
    [theme, toolbar, homepage, super::display::page(snap)].concat()
}
