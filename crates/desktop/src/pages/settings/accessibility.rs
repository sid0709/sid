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
    caret + &focus + &motion + &shortcuts() + &card(&links)
}

/// The commands whose keys can change, with their keys now. A key is chosen by pressing it in a
/// field that records (`settings.js`, `engine_cef::record_next_shortcut`), which names the command
/// that already has it and says when it is the command's own default.
fn shortcuts() -> String {
    let chosen = crate::shortcuts::current();
    let mac = cfg!(target_os = "macos");
    // The chords in use, for the page to say what a new one would take.
    let taken: Vec<_> = browser_core::taken_keys(&chosen, mac)
        .into_iter()
        .map(|(keys, label, command)| (keys, crate::locale::t(label), command))
        .collect();
    let messages = [
        ("press", "Press the new keys…"),
        ("need", "Hold Command, Control or Option with a key, or use a function key."),
        ("taken", "Already used by {}."),
        ("default", "This is the default."),
        ("ready", "Press Set to use these keys."),
        ("unknown", "Sid cannot use this key."),
    ]
    .map(|(name, text)| {
        format!(
            r#" data-msg-{name}="{}""#,
            super::esc(&crate::locale::t(text))
        )
    })
    .concat();
    let holder = format!(
        r#"<div hidden data-shortcut-taken="{}"{messages}></div>"#,
        super::esc(&serde_json::to_string(&taken).unwrap_or_else(|_| "[]".into())),
    );
    let rows: String = browser_core::REMAPPABLE
        .iter()
        .map(|command| {
            let default = command.default_keys(mac);
            let canonical = browser_core::KeyChord::parse(&default)
                .and_then(|chord| chord.canonical())
                .unwrap_or_else(|| default.clone());
            let own = chosen.get(command.name);
            let now = own.map_or(canonical.as_str(), String::as_str);
            let label = phrase("New keys for {}", &[&crate::locale::t(command.label)]);
            let detail = match own {
                Some(_) => phrase(
                    "{} (default {})",
                    &[&chord_text(now), &chord_text(&canonical)],
                ),
                None => phrase("Default: {}", &[&chord_text(&canonical)]),
            };
            let fields = hidden("name", command.name)
                + &hidden("keys", "")
                + &format!(
                    r#"<button class="field shortcut-capture" type="button" data-shortcut-capture data-command="{name}" data-default="{default}" data-current="{now}" aria-label="{label}">{shown}</button><span class="shortcut-note" data-shortcut-note role="status" aria-live="polite"></span>"#,
                    name = super::esc(command.name),
                    default = super::esc(&canonical),
                    now = super::esc(now),
                    label = label.html(),
                    shown = super::esc(&chord_text(now)),
                )
                + &own.map_or_else(String::new, |_| {
                    format!(
                        r#"<button class="button" type="button" data-shortcut-default>{}</button>"#,
                        crate::locale::t("Use default")
                    )
                });
            row(command.label, detail, &form("shortcut-set", BACK, &fields, "Set"))
        })
        .collect();
    group(
        "Keyboard shortcuts",
        "Click a shortcut, then press the keys you want. Sid says when they are already used. Changes take effect when Sid starts again, in pages too.",
        &(holder
            + &rows
            + &row(
                "Reset all shortcuts",
                "",
                &confirm(
                    "shortcuts-reset",
                    "confirm",
                    BACK,
                    "Reset",
                    "Reset every keyboard shortcut?",
                ),
            )),
    )
}

/// Keys as a person reads them: ⌘⇧T on the Mac, Ctrl+Shift+T elsewhere. The page writes the
/// same way for the keys it records (`prettyChord` in `settings.js`).
fn chord_text(keys: &str) -> String {
    let mac = cfg!(target_os = "macos");
    let mut rest = keys;
    let mut parts: Vec<String> = Vec::new();
    while let Some((word, tail)) = rest.split_once('-') {
        let symbol = match (word, mac) {
            ("ctrl", true) => "⌃",
            ("alt", true) => "⌥",
            ("shift", true) => "⇧",
            ("cmd", true) => "⌘",
            ("ctrl", false) => "Ctrl",
            ("alt", false) => "Alt",
            ("shift", false) => "Shift",
            ("cmd", false) => "Win",
            _ => break,
        };
        parts.push(symbol.to_owned());
        rest = tail;
    }
    let key = match rest {
        "escape" => "Esc".to_owned(),
        "enter" => "Enter".to_owned(),
        "backspace" => "Backspace".to_owned(),
        "delete" => "Delete".to_owned(),
        "pageup" => "Page Up".to_owned(),
        "pagedown" => "Page Down".to_owned(),
        "left" => "←".to_owned(),
        "right" => "→".to_owned(),
        "up" => "↑".to_owned(),
        "down" => "↓".to_owned(),
        other => {
            let mut chars = other.chars();
            match (chars.next(), chars.next()) {
                (Some(single), None) => single.to_uppercase().to_string(),
                _ => {
                    let mut word = other.to_owned();
                    word[..1].make_ascii_uppercase();
                    word
                }
            }
        }
    };
    parts.push(key);
    parts.join(if mac { "" } else { "+" })
}

#[cfg(test)]
mod tests {
    use super::chord_text;

    #[test]
    fn keys_are_written_the_way_a_person_reads_them() {
        let mac = cfg!(target_os = "macos");
        let (ctrl, shift, cmd) = if mac { ("⌃", "⇧", "⌘") } else { ("Ctrl", "Shift", "Win") };
        let join = if mac { "" } else { "+" };
        assert_eq!(chord_text("shift-cmd-y"), format!("{shift}{join}{cmd}{join}Y"));
        assert_eq!(chord_text("ctrl-,"), format!("{ctrl}{join},"));
        assert_eq!(chord_text("f6"), "F6");
        assert_eq!(chord_text("ctrl--"), format!("{ctrl}{join}-"));
    }
}
