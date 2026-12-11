use crate::app::system_pane::SystemPane;

use super::{PageSnapshot, controls::*};

const BACK: &str = "accessibility";
const STORE: &str =
    "https://chromewebstore.google.com/category/extensions/make_chrome_yours/accessibility";

pub(super) fn page(snap: &PageSnapshot) -> String {
    let caret = card(&row(
        "Navigate pages with a text cursor",
        "Press F7 to turn caret browsing on or off.",
        &switch(
            "caret",
            BACK,
            "Caret browsing",
            snap.preferences.web.caret_browsing,
        ),
    ));
    let mut links: String = [
        (
            "captions",
            "Caption preferences",
            "Use system captions for audio in Sid and other apps.",
        ),
        (
            "trackpad",
            "Swipe between pages",
            "Set how your trackpad navigates back and forward.",
        ),
        (
            "accessibility",
            "Your computer’s accessibility settings",
            "Screen reader, magnification, display and spoken content.",
        ),
    ]
    .into_iter()
    .filter(|(key, _, _)| {
        SystemPane::from_key(key)
            .and_then(SystemPane::address)
            .is_some()
    })
    .map(|(key, title, description)| {
        row(
            title,
            description,
            &submit("system-pane", key, BACK, "Open"),
        )
    })
    .collect();
    links.push_str(&row_link(
        "Add accessibility features",
        "Open the Chrome Web Store.",
        STORE,
    ));
    let focus = card(&row(
        "Highlight the focused object",
        "A ring around the link, button or field that has the keyboard, on pages that open afterward.",
        &switch(
            "focus-highlight",
            BACK,
            "Highlight the focused object",
            snap.preferences.web.focus_highlight,
        ),
    ));
    let motion = card(&row(
        "Reduce motion",
        "Panels and tabs appear without sliding, and the start page does not spin. Sid also follows your system’s Reduce motion setting.",
        &switch("reduce-motion", BACK, "Reduce motion", snap.reduce_motion),
    ));
    caret
        + &focus
        + &motion
        + &ask_anywhere(snap)
        + &super::shortcuts::keyboard_shortcuts()
        + &card(&links)
}

/// The keys that ask Sid from any app (macOS only, and only where the agent is on).
fn ask_anywhere(snap: &PageSnapshot) -> String {
    if !cfg!(target_os = "macos") || snap.preferences.ai_off || snap.guest {
        return String::new();
    }
    let choices: Vec<(&str, &str)> = browser_core::AskAnywhere::CHOICES
        .iter()
        .map(|choice| (choice.key(), choice.label()))
        .collect();
    card(&row(
        "Ask Sid from any app",
        "Press these keys in any app to open a small box, ask a question and read the answer there. It runs in the agent panel of your Sid window, which stays behind.",
        &segment(
            "ask-anywhere",
            BACK,
            "Ask Sid from any app",
            &choices,
            snap.preferences.ask_anywhere.key(),
            false,
        ),
    ))
}
