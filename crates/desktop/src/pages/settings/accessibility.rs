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
    caret + &focus + &motion + &super::shortcuts::keyboard_shortcuts() + &card(&links)
}
