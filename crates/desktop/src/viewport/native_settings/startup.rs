//! Settings > On Startup in GPUI: what Sid opens when it starts, the pages it opens, and asking
//! before it quits. Its rows, words and changes are the page's (`pages/settings/browsing.rs`).

use gpui::{AnyElement, Context, SharedString, prelude::*, px};

use super::{
    Look,
    parts::{button, card, row},
    wire::{button_row, form_row, menu_for, set, switch_row},
};
use crate::{
    locale::t,
    pages::PageSnapshot,
    window::{BrowserWindow, SettingsForm},
};

pub(super) fn render(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    let (tk, medium) = (look.tk, look.medium);
    if snap.guest {
        let only = row(
            tk,
            medium,
            t("Open the start page"),
            Some(t("Guest tabs are discarded when the window closes.").into()),
            Vec::new(),
        );
        return vec![card(tk, vec![only]).into_any_element()];
    }
    let preferences = &snap.preferences;
    let mode = if preferences.open_startup_pages {
        "pages"
    } else if snap.restore_session {
        "resume"
    } else {
        "start"
    };
    let choices = [
        ("start", t("Open the Start Page")),
        ("resume", t("Continue where you left off")),
        ("pages", t("Open a specific page or set of pages")),
    ]
    .map(|(value, name)| (value, SharedString::from(name)));
    let start = row(
        tk,
        medium,
        t("When Sid starts"),
        Some(
            t("Continue where you left off opens the windows and tabs you had open when you quit.")
                .into(),
        ),
        vec![
            menu_for(
                look,
                cx,
                ("startup-mode".into(), "startup-mode"),
                Vec::new(),
                &choices,
                mode,
            )
            .into_any_element(),
        ],
    );
    let mut cards = vec![card(tk, vec![start]).into_any_element()];
    if mode == "pages" {
        let mut pages: Vec<AnyElement> = preferences
            .startup_pages
            .iter()
            .enumerate()
            .map(|(index, address)| {
                let remove = button(
                    tk,
                    medium,
                    ("startup-remove", index),
                    t("Remove"),
                    set(cx, "startup-remove", address.clone()),
                );
                row(
                    tk,
                    medium,
                    address.clone(),
                    None,
                    vec![remove.into_any_element()],
                )
            })
            .collect();
        let add = SettingsForm {
            id: "startup-add".into(),
            key: "startup-add",
            fixed: Vec::new(),
            fields: vec![("value", SharedString::default())],
        };
        pages.push(form_row(
            look,
            cx,
            ("Add a page", None),
            &add,
            &[("value", "https://example.com", px(220.))],
            "Add",
        ));
        pages.push(button_row(
            look,
            "startup-current",
            (
                "Use current pages",
                Some(t("Replace this list with the websites open in this window.").into()),
            ),
            "Use current pages",
            set(cx, "startup-current", "use"),
        ));
        cards.push(card(tk, pages).into_any_element());
    }
    let mut quit = vec![switch_row(
        look,
        cx,
        "warn-on-quit",
        (
            "Warn before quitting",
            Some(t("Ask for confirmation when you quit Sid from this window.").into()),
        ),
        preferences.warn_on_quit,
    )];
    if cfg!(target_os = "macos") {
        quit.push(switch_row(
            look,
            cx,
            "hold-to-quit",
            (
                "Hold ⌘Q to quit",
                Some(t("Sid quits only when ⌘Q is held down for a moment, so a stray press does not close every window. Quit Sid in the menu still quits at once.").into()),
            ),
            !preferences.quit_at_once,
        ));
    }
    cards.push(card(tk, quit).into_any_element());
    cards
}
