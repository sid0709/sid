//! Recording a keyboard shortcut from the Settings page.
//!
//! A page cannot see the keys Sid binds (⌘T, ⌘W and the rest): the page's keyboard handler takes
//! them before the page does (`client/keyboard.rs`). While the Settings page is recording, the
//! next key press that is not a modifier is taken here instead, written the way the keymap writes
//! a chord, and given to the page, which shows it. The page switches recording on when its button
//! is pressed (`sid://settings/apply/record-shortcut`) and off again when it loses the keys; one
//! chord ends it, and so does a short wait, so that the keyboard is never held for long.

use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

use browser_core::KeyChord;

/// How long a recording waits for a key.
const LIMIT: Duration = Duration::from_secs(30);

static ARMED: Mutex<Option<Instant>> = Mutex::new(None);

/// Starts or ends recording: the next chord pressed in a Settings page is reported to that page.
pub fn record_next_shortcut(on: bool) {
    *ARMED.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = on.then(Instant::now);
}

/// What a key press is while recording.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Recorded {
    /// A modifier on its own: the chord is not finished.
    Modifier,
    /// The chord, written as the keymap writes it (empty for a key Sid cannot bind), and whether it
    /// is one a person may choose.
    Chord { keys: String, usable: bool },
}

/// Whether `code` is a key that only modifies (Shift, Control, Option, the Command keys, Caps Lock).
fn is_modifier(code: i32) -> bool {
    matches!(code, 0x10..=0x12 | 0x14 | 0x5b..=0x5d | 0xa0..=0xa5)
}

/// What the press is, and whether it ends the recording: `address` is the page that has the keys.
/// None when nothing is being recorded or the page is not Settings.
pub(crate) fn capture(chord: KeyChord, address: &str) -> Option<Recorded> {
    if !address.starts_with("sid://settings") {
        return None;
    }
    let mut armed = ARMED.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if armed.is_some_and(|since| since.elapsed() > LIMIT) {
        *armed = None;
    }
    armed.as_ref()?;
    if is_modifier(chord.code) {
        return Some(Recorded::Modifier);
    }
    *armed = None;
    let keys = chord.canonical().unwrap_or_default();
    let usable = KeyChord::parse(&keys).is_some();
    Some(Recorded::Chord { keys, usable })
}

/// The script that hands a recorded chord to the Settings page.
pub(crate) fn script(keys: &str, usable: bool) -> String {
    let report = serde_json::json!({ "keys": keys, "usable": usable });
    format!("window.sidShortcutRecorded && window.sidShortcutRecorded({report});")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chord(code: i32, command: bool, shift: bool) -> KeyChord {
        KeyChord {
            code,
            command,
            control: false,
            alt: false,
            shift,
        }
    }

    #[test]
    fn a_chord_is_taken_once_while_recording_in_settings_only() {
        record_next_shortcut(false);
        assert_eq!(capture(chord(0x54, true, false), "sid://settings/accessibility"), None);

        record_next_shortcut(true);
        // Not Settings: the keys stay with the page and the recording waits.
        assert_eq!(capture(chord(0x54, true, false), "https://example.org/"), None);
        // A modifier is not yet a chord.
        assert_eq!(
            capture(chord(0x5b, true, false), "sid://settings/accessibility"),
            Some(Recorded::Modifier)
        );
        assert_eq!(
            capture(chord(0x59, true, true), "sid://settings/accessibility"),
            Some(Recorded::Chord {
                keys: "shift-cmd-y".into(),
                usable: true
            })
        );
        // One chord ends it.
        assert_eq!(capture(chord(0x59, true, true), "sid://settings/accessibility"), None);

        // A plain letter is reported but is not one a person may choose.
        record_next_shortcut(true);
        assert_eq!(
            capture(chord(0x59, false, false), "sid://settings/accessibility"),
            Some(Recorded::Chord {
                keys: "y".into(),
                usable: false
            })
        );
        record_next_shortcut(false);
    }

    #[test]
    fn the_script_carries_the_chord_as_data() {
        assert_eq!(
            script("cmd-\\", true),
            r#"window.sidShortcutRecorded && window.sidShortcutRecorded({"keys":"cmd-\\","usable":true});"#
        );
    }
}
