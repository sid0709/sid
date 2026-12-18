//! The keyboard shortcut recorder of Settings drawn in GPUI. While its sheet is open, every key
//! pressed in the window is taken before Sid's shortcuts (`App::intercept_keystrokes`), written as
//! the keymap writes a chord, and judged as the page's dialog judges it (`pages/settings.js`):
//! Escape closes, Return saves what may be saved, and a chord is one Sid cannot use, one that needs
//! a modifier, the one set now, another command's, the default, or ready to be saved.

use browser_core::KeyChord;
use gpui::{Context, Keystroke, Subscription, Window};

use super::BrowserWindow;

/// What the recorder made of the keys pressed last.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Heard {
    Listening,
    /// A key Sid cannot bind.
    Unknown,
    /// Keys that need Command, Control or Option, or a function key.
    Need,
    /// The keys the command has now.
    Current,
    /// Keys another command has, by its name.
    Taken(&'static str),
    Default,
    Ready,
}

/// The command whose keys are being changed, and what was heard.
pub(crate) struct ShortcutRecorder {
    pub command: &'static str,
    pub label: &'static str,
    pub current: String,
    pub default: String,
    /// The keys pressed last, as the keymap writes them.
    pub keys: Option<String>,
    pub heard: Heard,
    /// What Save sends, once something may be saved: nothing for the command's default.
    pub save: Option<String>,
    _taking: Subscription,
}

/// The keys of a keystroke as the keymap writes a chord, and whether a person may choose them:
/// no keys for a key Sid cannot bind.
pub(crate) fn chord_of(keystroke: &Keystroke) -> (String, bool) {
    let held = &keystroke.modifiers;
    let mut text = String::new();
    for (down, word) in [
        (held.control, "ctrl"),
        (held.alt, "alt"),
        (held.shift, "shift"),
        (held.platform, "cmd"),
    ] {
        if down {
            text.push_str(word);
            text.push('-');
        }
    }
    text.push_str(&keystroke.key);
    if let Some(chord) = KeyChord::parse(&text) {
        return (chord.canonical().unwrap_or(text), true);
    }
    // A key Sid knows, pressed without what makes it a chord, is shown and refused.
    if KeyChord::parse(&format!("cmd-{}", keystroke.key)).is_some() {
        return (text, false);
    }
    (String::new(), false)
}

/// What the page's dialog says of `keys` pressed for `command`, with its keys now and its
/// default, given the keys in use (`browser_core::taken_keys`): what was heard, and what Save
/// would send.
pub(crate) fn judge(
    (keys, usable): (&str, bool),
    (command, current, default): (&str, &str, &str),
    taken: &[(String, &'static str, Option<&'static str>)],
) -> (Heard, Option<String>) {
    if keys.is_empty() {
        return (Heard::Unknown, None);
    }
    if !usable {
        return (Heard::Need, None);
    }
    if keys == current {
        return (Heard::Current, None);
    }
    if let Some((_, owner, _)) = taken
        .iter()
        .find(|(chord, _, name)| chord == keys && *name != Some(command))
    {
        return (Heard::Taken(owner), None);
    }
    // The command's own default is kept as no choice at all.
    if keys == default {
        (Heard::Default, Some(String::new()))
    } else {
        (Heard::Ready, Some(keys.to_owned()))
    }
}

impl BrowserWindow {
    /// Opens the recorder for `command`: from now on the window's keys are taken until it closes.
    pub(crate) fn open_shortcut_recorder(
        &mut self,
        (command, label): (&'static str, &'static str),
        (current, default): (String, String),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let handle = window.window_handle();
        let view = cx.entity().downgrade();
        let taking = cx.intercept_keystrokes(move |event, window, cx| {
            if window.window_handle() != handle {
                return;
            }
            let keystroke = event.keystroke.clone();
            let taken = view
                .update(cx, |view, cx| view.heard_keys(&keystroke, window, cx))
                .unwrap_or(false);
            if taken {
                cx.stop_propagation();
            }
        });
        self.settings_menu = None;
        self.settings_recorder = Some(ShortcutRecorder {
            command,
            label,
            current,
            default,
            keys: None,
            heard: Heard::Listening,
            save: None,
            _taking: taking,
        });
        cx.notify();
    }

    /// Closes the recorder: the keys are the window's again.
    pub(crate) fn close_shortcut_recorder(&mut self, cx: &mut Context<Self>) {
        self.settings_recorder = None;
        cx.notify();
    }

    /// Saves `keys` for the command being recorded, as the page's dialog sends them.
    pub(crate) fn save_shortcut(
        &mut self,
        keys: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(recorder) = self.settings_recorder.take() else {
            return;
        };
        self.change_setting_form(
            "shortcut-set",
            &[("name", recorder.command), ("keys", &keys)],
            window,
            cx,
        );
    }

    /// A key pressed while the recorder is open. Whether it was taken.
    fn heard_keys(
        &mut self,
        keystroke: &Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(recorder) = self.settings_recorder.as_ref() else {
            return false;
        };
        let (keys, usable) = chord_of(keystroke);
        match keys.as_str() {
            "escape" => self.close_shortcut_recorder(cx),
            "enter" => {
                if let Some(save) = recorder.save.clone() {
                    self.save_shortcut(save, window, cx);
                }
            }
            _ => {
                let mac = cfg!(target_os = "macos");
                let taken = browser_core::taken_keys(&crate::shortcuts::current(), mac);
                let (heard, save) = judge(
                    (&keys, usable),
                    (recorder.command, &recorder.current, &recorder.default),
                    &taken,
                );
                if let Some(recorder) = self.settings_recorder.as_mut() {
                    // A key Sid cannot bind leaves the keys shown as they were.
                    if !keys.is_empty() {
                        recorder.keys = Some(keys);
                    }
                    recorder.heard = heard;
                    recorder.save = save;
                }
                cx.notify();
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use gpui::Keystroke;

    use super::*;

    #[test]
    fn a_keystroke_is_written_as_the_keymap_writes_a_chord() {
        let chord = |text: &str| chord_of(&Keystroke::parse(text).unwrap());
        assert_eq!(chord("cmd-shift-y"), ("shift-cmd-y".to_owned(), true));
        assert_eq!(chord("f6"), ("f6".to_owned(), true));
        // A letter alone is shown, but a person may not choose it.
        assert_eq!(chord("y"), ("y".to_owned(), false));
        assert_eq!(chord("escape"), ("escape".to_owned(), false));
    }

    #[test]
    fn keys_are_judged_as_the_page_judges_them() {
        let taken = vec![
            ("cmd-t".to_owned(), "New tab", Some("new-tab")),
            ("cmd-q".to_owned(), "Quit", None),
        ];
        let command = ("reopen", "shift-cmd-t", "shift-cmd-t");
        assert_eq!(judge(("", false), command, &taken), (Heard::Unknown, None));
        assert_eq!(judge(("y", false), command, &taken), (Heard::Need, None));
        assert_eq!(
            judge(("shift-cmd-t", true), command, &taken).0,
            Heard::Current
        );
        assert_eq!(
            judge(("cmd-t", true), command, &taken),
            (Heard::Taken("New tab"), None)
        );
        // Keys the system keeps have no command, and are taken all the same.
        assert_eq!(
            judge(("cmd-q", true), command, &taken).0,
            Heard::Taken("Quit")
        );
        assert_eq!(
            judge(("ctrl-alt-r", true), command, &taken),
            (Heard::Ready, Some("ctrl-alt-r".to_owned()))
        );
        // Back to the default is no choice at all.
        let changed = ("reopen", "ctrl-alt-r", "shift-cmd-t");
        assert_eq!(
            judge(("shift-cmd-t", true), changed, &taken),
            (Heard::Default, Some(String::new()))
        );
    }
}
