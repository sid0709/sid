//! Settings > Accessibility > Keyboard shortcuts: each command's keys as keycaps with a Change
//! button, and the one dialog that changes them. While the dialog is open the engine holds the
//! keys pressed in the page (`engine_cef::record_next_shortcut`), before Sid's shortcuts and
//! Chromium's, and hands each chord to the dialog (`settings.js`), which shows it, says what
//! already has it or that it is the default, and keeps it only when Save is pressed.

use std::collections::BTreeMap;

use super::{controls::*, esc};
use crate::locale::t;

const BACK: &str = "accessibility";

/// The rows of the commands and the dialog, as a group of the Accessibility page.
pub(super) fn keyboard_shortcuts() -> String {
    let chosen = crate::shortcuts::current();
    let mac = cfg!(target_os = "macos");
    let rows: String = browser_core::REMAPPABLE
        .iter()
        .map(|command| {
            let default = canonical(&command.default_keys(mac));
            let own = chosen.get(command.name);
            // Keys written before in another order read as the same chord.
            let now = own.map_or_else(|| default.clone(), |keys| canonical(keys));
            let detail = match own {
                Some(_) => phrase("Changed from {}", &[&chord_text(&default)]),
                None => Text::Words(""),
            };
            let control = format!(
                r#"<span class="shortcut-control"><span class="keycaps" aria-hidden="true">{caps}</span><button type="button" class="button" data-shortcut-change data-command="{name}" data-label="{label}" data-current="{now}" data-default="{default}" aria-label="{aria}">{change}</button></span>"#,
                caps = keycaps(&now),
                name = esc(command.name),
                label = esc(t(command.label)),
                now = esc(&now),
                default = esc(&default),
                aria = phrase("New keys for {}", &[&t(command.label)]).html(),
                change = "Change…".into_text().html(),
            );
            row(command.label, detail, &control)
        })
        .collect();
    let reset = row(
        "Reset all shortcuts",
        "",
        &confirm(
            "shortcuts-reset",
            "confirm",
            BACK,
            "Reset",
            "Reset every keyboard shortcut?",
        ),
    );
    group(
        "Keyboard shortcuts",
        "Press Change, then the keys you want. A new shortcut works at once, in pages too.",
        &(rows + &reset + &dialog(&chosen, mac)),
    )
}

/// The dialog every Change button opens, filled in for its command by the page's script.
fn dialog(chosen: &BTreeMap<String, String>, mac: bool) -> String {
    // The chords in use, for the dialog to say what a new one would take.
    let taken: Vec<_> = browser_core::taken_keys(chosen, mac)
        .into_iter()
        .map(|(keys, label, command)| (keys, t(label), command))
        .collect();
    let messages = [
        ("title", "Shortcut for {}"),
        (
            "need",
            "Hold Command, Control or Option with a key, or use a function key.",
        ),
        ("taken", "Already used by {}."),
        ("default", "This is the default."),
        ("current", "This is the shortcut now."),
        ("ready", "Press Save to use these keys."),
        ("unknown", "Sid cannot use this key."),
    ]
    .map(|(name, text)| format!(r#" data-msg-{name}="{}""#, esc(t(text))))
    .concat();
    format!(
        r#"<dialog class="sheet shortcut-sheet" data-shortcut-dialog data-shortcut-taken="{taken}"{messages} aria-labelledby="shortcut-title"><h2 id="shortcut-title" data-shortcut-title></h2><p>{intro}</p><div class="shortcut-stage" data-shortcut-stage data-state="listening"><div class="keycaps keycaps-large" data-shortcut-preview></div><div class="shortcut-listening">{listening}</div></div><p class="shortcut-status" data-shortcut-status role="status" aria-live="polite"></p><p class="shortcut-default">{default_label} <span class="keycaps" data-shortcut-default-keys></span></p><form class="sheet-actions" method="post" action="{action}"><!--sid-form-token-->{name}{keys}<button type="button" class="button" data-shortcut-reset>{use_default}</button><span class="sheet-spacer"></span><button type="button" class="button" data-shortcut-cancel>{cancel}</button><button type="submit" class="button primary" data-shortcut-save disabled>{save}</button></form><p class="shortcut-footnote">{footnote}</p></dialog>"#,
        taken = esc(&serde_json::to_string(&taken).unwrap_or_else(|_| "[]".into())),
        intro = "Press the keys you want. Sid holds them here, so they do nothing else while this is open."
            .into_text()
            .html(),
        listening = "Listening for keys…".into_text().html(),
        default_label = "Default shortcut".into_text().html(),
        action = esc(&action("shortcut-set", BACK)),
        name = hidden("name", ""),
        keys = hidden("keys", ""),
        use_default = "Use default".into_text().html(),
        cancel = "Cancel".into_text().html(),
        save = "Save".into_text().html(),
        footnote = "Keys the system keeps for itself never reach Sid.".into_text().html(),
    )
}

/// Keys as the keymap writes them, in one order.
pub(crate) fn canonical(keys: &str) -> String {
    browser_core::KeyChord::parse(keys)
        .and_then(|chord| chord.canonical())
        .unwrap_or_else(|| keys.to_owned())
}

/// The keys of a chord as a person reads them, one by one: ⌘ ⇧ T on the Mac, Ctrl Shift T
/// elsewhere. The page shows the keys it records the same way (`keyParts` in `settings.js`).
pub(crate) fn chord_parts(keys: &str) -> Vec<String> {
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
    parts
}

/// The keys of a chord in one line of text, for a sentence.
pub(crate) fn chord_text(keys: &str) -> String {
    chord_parts(keys).join(if cfg!(target_os = "macos") { "" } else { "+" })
}

/// The keys of a chord as keycaps.
fn keycaps(keys: &str) -> String {
    chord_parts(keys)
        .iter()
        .map(|part| format!(r#"<kbd class="keycap">{}</kbd>"#, esc(part)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{chord_text, keycaps};

    #[test]
    fn keys_are_written_the_way_a_person_reads_them() {
        let mac = cfg!(target_os = "macos");
        let (ctrl, shift, cmd) = if mac {
            ("⌃", "⇧", "⌘")
        } else {
            ("Ctrl", "Shift", "Win")
        };
        let join = if mac { "" } else { "+" };
        assert_eq!(
            chord_text("shift-cmd-y"),
            format!("{shift}{join}{cmd}{join}Y")
        );
        assert_eq!(chord_text("ctrl-,"), format!("{ctrl}{join},"));
        assert_eq!(chord_text("f6"), "F6");
        assert_eq!(chord_text("ctrl--"), format!("{ctrl}{join}-"));
    }

    #[test]
    fn each_key_is_a_keycap() {
        let mac = cfg!(target_os = "macos");
        let shift = if mac { "⇧" } else { "Shift" };
        assert_eq!(
            keycaps("shift-cmd-m")
                .matches(r#"<kbd class="keycap">"#)
                .count(),
            3
        );
        assert!(keycaps("shift-cmd-m").contains(&format!(r#"<kbd class="keycap">{shift}</kbd>"#)));
        assert!(
            keycaps("alt-<").contains("&lt;"),
            "a key is written as text, never as markup"
        );
    }

    #[test]
    fn the_page_has_one_dialog_and_a_change_button_per_command() {
        let html = super::keyboard_shortcuts();
        assert_eq!(html.matches("data-shortcut-dialog").count(), 1);
        assert_eq!(
            html.matches("data-shortcut-change").count(),
            browser_core::REMAPPABLE.len()
        );
        // Save waits for keys, and the form the dialog sends is the one Settings already takes.
        assert!(html.contains("data-shortcut-save disabled"));
        assert!(html.contains("sid://settings/apply/shortcut-set?back=accessibility"));
        assert!(html.contains("<!--sid-form-token-->"));
    }
}
