//! Settings > Accessibility in GPUI: caret browsing, the focus ring, less motion, asking Sid from
//! any app, the keyboard shortcuts (`shortcuts.rs`), and the computer's own settings. Its rows,
//! words and changes are the page's (`pages/settings/accessibility.rs`).

use browser_core::AskAnywhere;
use gpui::{AnyElement, Context, prelude::*};

use super::{
    Look,
    parts::{card, link_row},
    shortcuts,
    wire::{button_row, chips_row, go, set, switch_row},
};
use crate::{app::system_pane::SystemPane, locale::t, pages::PageSnapshot, window::BrowserWindow};

const STORE: &str =
    "https://chromewebstore.google.com/category/extensions/make_chrome_yours/accessibility";

pub(super) fn render(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    let web = &snap.preferences.web;
    let tk = look.tk;
    let mut cards = vec![
        card(
            tk,
            vec![switch_row(
                look,
                cx,
                "caret",
                (
                    "Navigate pages with a text cursor",
                    Some(t("Press F7 to turn caret browsing on or off.").into()),
                ),
                web.caret_browsing,
            )],
        )
        .into_any_element(),
        card(
            tk,
            vec![switch_row(
                look,
                cx,
                "focus-highlight",
                (
                    "Highlight the focused object",
                    Some(t("A ring around the link, button or field that has the keyboard, on pages that open afterward.").into()),
                ),
                web.focus_highlight,
            )],
        )
        .into_any_element(),
        card(
            tk,
            vec![switch_row(
                look,
                cx,
                "reduce-motion",
                (
                    "Reduce motion",
                    Some(t("Panels and tabs appear without sliding, and the start page does not spin. Sid also follows your system’s Reduce motion setting.").into()),
                ),
                snap.reduce_motion,
            )],
        )
        .into_any_element(),
    ];
    // The keys that ask Sid from any app: macOS only, and only where the agent is on.
    if cfg!(target_os = "macos") && !snap.preferences.ai_off && !snap.guest {
        let choices: Vec<(&'static str, &'static str)> = AskAnywhere::CHOICES
            .iter()
            .map(|choice| (choice.key(), choice.label()))
            .collect();
        cards.push(
            card(
                tk,
                vec![chips_row(
                    look,
                    cx,
                    "ask-anywhere",
                    (
                        "Ask Sid from any app",
                        Some(t("Press these keys in any app to open a small box, ask a question and read the answer there. It runs in the agent panel of your Sid window, which stays behind.").into()),
                    ),
                    &choices,
                    snap.preferences.ask_anywhere.key(),
                    false,
                )],
            )
            .into_any_element(),
        );
    }
    cards.push(shortcuts::group(look, cx));
    let mut links: Vec<AnyElement> = [
        (
            "captions",
            "Caption preferences",
            t("Use system captions for audio in Sid and other apps."),
        ),
        (
            "trackpad",
            "Swipe between pages",
            t("Set how your trackpad navigates back and forward."),
        ),
        (
            "accessibility",
            "Your computer’s accessibility settings",
            t("Screen reader, magnification, display and spoken content."),
        ),
    ]
    .into_iter()
    .filter(|(key, _, _)| {
        SystemPane::from_key(key)
            .and_then(SystemPane::address)
            .is_some()
    })
    .map(|(key, title, detail)| {
        button_row(
            look,
            key,
            (title, Some(detail.into())),
            "Open",
            set(cx, "system-pane", key),
        )
    })
    .collect();
    links.push(link_row(
        tk,
        look.medium,
        "accessibility-store",
        (
            t("Add accessibility features").into(),
            Some(t("Open the Chrome Web Store.").into()),
        ),
        None,
        go(cx, STORE),
    ));
    cards.push(card(tk, links).into_any_element());
    cards
}

/// The sheet open over Accessibility, if one is: the recorder, or the question before every
/// shortcut is reset.
pub(super) fn sheet(look: &Look, cx: &Context<BrowserWindow>) -> Option<AnyElement> {
    if let Some(recorder) = look.browser.settings_recorder.as_ref() {
        return Some(shortcuts::recorder_sheet(look, cx, recorder));
    }
    let open = look.browser.settings_sheet.as_ref()?;
    (open.as_ref() == shortcuts::RESET).then(|| shortcuts::reset_sheet(look, cx))
}
