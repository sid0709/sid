//! Settings > Appearance in GPUI: the theme (`theme.rs`), pages drawn dark, the toolbar's buttons,
//! where the tabs and panels go, the home page, the tab's preview card, and the sizes and fonts of
//! pages (`display.rs`).

use browser_core::BookmarkBar;
use gpui::{AnyElement, Context, SharedString, prelude::*, px};

use super::{
    Look, display,
    parts::{button, card, row},
    theme,
    wire::{chips_row, form_field, menu_for, named, send_form, set, switch_row},
};
use crate::{
    locale::t,
    pages::PageSnapshot,
    window::{BrowserWindow, SettingsForm},
};

/// The value a switch-like choice sends for `enabled`.
fn on(enabled: bool) -> &'static str {
    if enabled { "on" } else { "off" }
}

pub(super) fn render(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    let tk = look.tk;
    let dark = card(
        tk,
        vec![switch_row(
            look,
            cx,
            "force-dark",
            (
                "Dark mode for web pages",
                Some(t("Draws pages that have no dark style of their own in dark colors, in every tab. Some pictures and pages can look off; turn it off if one does.").into()),
            ),
            snap.preferences.web.force_dark,
        )],
    );
    let mut cards = vec![
        theme::card_for(snap, look, cx),
        dark.into_any_element(),
        hutchpet(snap, look, cx),
        toolbar(snap, look, cx),
        layout(snap, look, cx),
    ];
    cards.extend(display::render(snap, look, cx));
    cards
}

/// Sid's sloth floating over the desktop: shown or not, who plays it and how big it stands. Its own menu (a right
/// click on it) changes the same preferences.
fn hutchpet(snap: &PageSnapshot, look: &Look, cx: &Context<BrowserWindow>) -> AnyElement {
    let pet = snap.preferences.hutchpet;
    let characters: Vec<(&'static str, &'static str)> = browser_core::PetCharacter::OPTIONS
        .iter()
        .map(|(_, key, name)| (*key, *name))
        .collect();
    let sizes: Vec<(&'static str, &'static str)> = browser_core::PetSize::OPTIONS
        .iter()
        .map(|(_, key, name)| (*key, *name))
        .collect();
    card(
        look.tk,
        vec![
            switch_row(
                look,
                cx,
                "hutchpet",
                (
                    "HutchPet",
                    Some(t("Your mini pet: a small sloth floats over every app and acts out what the agent is doing, so you see when Sid works, waits for you or is done. Press it to open the agent, drag it to move it, right-click it for its menu, where you can also hide it.").into()),
                ),
                pet.shown,
            ),
            chips_row(
                look,
                cx,
                "hutchpet-character",
                ("Character", None),
                &characters,
                pet.character.key(),
                !pet.shown,
            ),
            chips_row(
                look,
                cx,
                "hutchpet-size",
                ("Size", None),
                &sizes,
                pet.size.key(),
                !pet.shown,
            ),
        ],
    )
    .into_any_element()
}

/// The buttons the toolbar shows besides back, forward and reload.
fn toolbar(snap: &PageSnapshot, look: &Look, cx: &Context<BrowserWindow>) -> AnyElement {
    let buttons = &snap.preferences.toolbar;
    let mut rows = vec![
        row(
            look.tk,
            look.medium,
            t("Customize your toolbar"),
            Some(t("The buttons the toolbar shows besides back, forward and reload.").into()),
            Vec::new(),
        ),
        switch_row(
            look,
            cx,
            "home-button",
            ("Home", Some(t("The same as Show home button, below.").into())),
            snap.show_home_button,
        ),
        switch_row(
            look,
            cx,
            "download-button",
            (
                "Downloads",
                Some(t("Always in the toolbar. When off, it shows during a download and for a day afterward.").into()),
            ),
            snap.show_download_button,
        ),
    ];
    for (key, label, detail, enabled) in [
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
    ] {
        rows.push(switch_row(
            look,
            cx,
            key,
            (label, Some(t(detail).into())),
            enabled,
        ));
    }
    card(look.tk, rows).into_any_element()
}

/// Where the tabs, the bookmarks and the agent's panel go, the home page, and the tab's preview.
fn layout(snap: &PageSnapshot, look: &Look, cx: &Context<BrowserWindow>) -> AnyElement {
    let (tk, medium) = (look.tk, look.medium);
    let bookmarks = match snap.bookmark_bar {
        BookmarkBar::Always => "always",
        BookmarkBar::StartPage => "start",
        BookmarkBar::Hidden => "hidden",
    };
    let mut rows = vec![chips_row(
        look,
        cx,
        "horizontal-tabs",
        ("Tabs", None),
        &[("off", "In a sidebar"), ("on", "Across the top")],
        on(snap.horizontal_tabs),
        false,
    )];
    rows.extend(home(snap, look, cx));
    let bar = menu_for(
        look,
        cx,
        ("bookmark-bar".into(), "bookmark-bar"),
        Vec::new(),
        &named(&[
            ("always", "Always show"),
            ("start", "Only show on Start Page"),
            ("hidden", "Always hide"),
        ]),
        bookmarks,
    );
    rows.push(row(
        tk,
        medium,
        t("Bookmarks bar"),
        Some(t("Saved pages under the toolbar.").into()),
        vec![bar.into_any_element()],
    ));
    if !snap.horizontal_tabs {
        rows.push(switch_row(
            look,
            cx,
            "show-tabs",
            ("Show the sidebar", None),
            !snap.hide_tabs,
        ));
    }
    let side = menu_for(
        look,
        cx,
        ("agent-panel-left".into(), "agent-panel-left"),
        Vec::new(),
        &named(&[("on", "Left"), ("off", "Right")]),
        on(snap.agent_panel_left),
    );
    rows.push(row(
        tk,
        medium,
        t("Side panel position"),
        Some(t("Where the agent panel opens, beside the page.").into()),
        vec![side.into_any_element()],
    ));
    let previews = &snap.preferences.tab_previews;
    rows.push(row(
        tk,
        medium,
        t("Tab hover preview card"),
        None,
        Vec::new(),
    ));
    rows.push(switch_row(
        look,
        cx,
        "preview-images",
        (
            "Show tab preview images",
            Some(t("A picture of the page as you last saw it.").into()),
        ),
        previews.images,
    ));
    rows.push(switch_row(
        look,
        cx,
        "preview-memory",
        (
            "Show tab memory usage",
            Some(t("The memory reported by Chromium’s Task Manager. The card always shows usage over 800 MB.").into()),
        ),
        previews.memory,
    ));
    rows.push(switch_row(
        look,
        cx,
        "full-urls",
        (
            "Always show full addresses",
            Some(t("Show the whole URL in the toolbar.").into()),
        ),
        snap.show_full_urls,
    ));
    card(tk, rows).into_any_element()
}

/// The home button, and with it the page it opens: the Start Page, or an address typed here.
fn home(snap: &PageSnapshot, look: &Look, cx: &Context<BrowserWindow>) -> Vec<AnyElement> {
    let url = &snap.preferences.home_url;
    let said: SharedString = if !snap.show_home_button {
        t("Disabled").into()
    } else if url.is_empty() {
        t("Start Page").into()
    } else {
        url.clone().into()
    };
    let mut rows = vec![switch_row(
        look,
        cx,
        "home-button",
        ("Show home button", Some(said)),
        snap.show_home_button,
    )];
    if snap.show_home_button {
        let form = SettingsForm {
            id: "home-url".into(),
            key: "home-url",
            fixed: Vec::new(),
            fields: vec![("value", SharedString::from(url.clone()))],
        };
        let mut controls = vec![
            form_field(
                look,
                cx,
                &form,
                ("value", t("Enter custom web address"), px(220.)),
            ),
            button(
                look.tk,
                look.medium,
                "home-url-send",
                t("Save"),
                send_form(cx, &form),
            )
            .into_any_element(),
        ];
        if !url.is_empty() {
            controls.push(
                button(
                    look.tk,
                    look.medium,
                    "home-url-start",
                    t("Use Start Page"),
                    set(cx, "home-url", ""),
                )
                .into_any_element(),
            );
        }
        rows.push(row(
            look.tk,
            look.medium,
            t("Home page"),
            Some(t("Use the Start Page or enter a custom web address.").into()),
            controls,
        ));
    }
    rows
}
