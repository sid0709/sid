//! Keyboard shortcuts a person can change: the browser's main commands, their default keys,
//! and keys as Sid's keymap writes them (`cmd-shift-y`, `ctrl-f6`), read into the key code and
//! modifiers a page's key events carry, so that a changed shortcut works inside pages too.

use crate::BrowserShortcut;

/// A key with its modifiers, as Chromium reports a key press (Windows virtual-key codes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyChord {
    pub code: i32,
    pub command: bool,
    pub control: bool,
    pub alt: bool,
    pub shift: bool,
}

impl KeyChord {
    /// Reads modifiers and a key joined by `-`. A chord needs Command, Control or Option, or
    /// a function key, so that it never takes a typed letter.
    pub fn parse(text: &str) -> Option<Self> {
        let chord = Self::parse_any(text)?;
        let function_key = (0x70..=0x7b).contains(&chord.code);
        (chord.command || chord.control || chord.alt || function_key).then_some(chord)
    }

    /// Reads modifiers and a key without asking that the chord is one a person may choose: for
    /// the keys Sid keeps for itself (Shift+Escape).
    fn parse_any(text: &str) -> Option<Self> {
        let text = text.trim().to_ascii_lowercase();
        // The key "-" itself ends the text as "--".
        let (modifiers, key) = match text.strip_suffix("--") {
            Some(rest) => (rest, "-"),
            None => text.rsplit_once('-').unwrap_or(("", text.as_str())),
        };
        let mut chord = Self {
            code: code(key)?,
            command: false,
            control: false,
            alt: false,
            shift: false,
        };
        for modifier in modifiers.split('-').filter(|part| !part.is_empty()) {
            match modifier {
                "cmd" | "command" | "super" => chord.command = true,
                "ctrl" | "control" => chord.control = true,
                "alt" | "option" => chord.alt = true,
                "shift" => chord.shift = true,
                _ => return None,
            }
        }
        Some(chord)
    }

    /// The chord as the keymap writes it, with the modifiers in one order (`ctrl-alt-shift-cmd-y`),
    /// so that two writings of a chord are the same text. None for a key `parse` does not know.
    pub fn canonical(&self) -> Option<String> {
        let mut text = String::new();
        for (down, word) in [
            (self.control, "ctrl"),
            (self.alt, "alt"),
            (self.shift, "shift"),
            (self.command, "cmd"),
        ] {
            if down {
                text.push_str(word);
                text.push('-');
            }
        }
        text.push_str(&key_name(self.code)?);
        Some(text)
    }
}

/// The virtual-key code of a key's name.
fn code(key: &str) -> Option<i32> {
    let mut chars = key.chars();
    if let (Some(single), None) = (chars.next(), chars.clone().next()) {
        return match single {
            'a'..='z' => Some(single.to_ascii_uppercase() as i32),
            '0'..='9' => Some(single as i32),
            ',' => Some(0xbc),
            '.' => Some(0xbe),
            '-' => Some(0xbd),
            '=' => Some(0xbb),
            '[' => Some(0xdb),
            ']' => Some(0xdd),
            '/' => Some(0xbf),
            ';' => Some(0xba),
            '\'' => Some(0xde),
            '`' => Some(0xc0),
            '\\' => Some(0xdc),
            _ => None,
        };
    }
    match key {
        "space" => Some(0x20),
        "enter" => Some(0x0d),
        "tab" => Some(0x09),
        "escape" => Some(0x1b),
        "backspace" => Some(0x08),
        "delete" => Some(0x2e),
        "left" => Some(0x25),
        "up" => Some(0x26),
        "right" => Some(0x27),
        "down" => Some(0x28),
        "home" => Some(0x24),
        "end" => Some(0x23),
        "pageup" => Some(0x21),
        "pagedown" => Some(0x22),
        _ => {
            let number: i32 = key.strip_prefix('f')?.parse().ok()?;
            (1..=12).contains(&number).then_some(0x70 + number - 1)
        }
    }
}

/// The name of a virtual-key code in the keymap's writing: the inverse of `code`.
fn key_name(code: i32) -> Option<String> {
    let named = match code {
        0x41..=0x5a | 0x30..=0x39 => {
            return char::from_u32(code as u32).map(|c| c.to_ascii_lowercase().to_string());
        }
        0xbc => ",",
        0xbe => ".",
        0xbd => "-",
        0xbb => "=",
        0xdb => "[",
        0xdd => "]",
        0xbf => "/",
        0xba => ";",
        0xde => "'",
        0xc0 => "`",
        0xdc => "\\",
        0x20 => "space",
        0x0d => "enter",
        0x09 => "tab",
        0x1b => "escape",
        0x08 => "backspace",
        0x2e => "delete",
        0x25 => "left",
        0x26 => "up",
        0x27 => "right",
        0x28 => "down",
        0x24 => "home",
        0x23 => "end",
        0x21 => "pageup",
        0x22 => "pagedown",
        0x70..=0x7b => return Some(format!("f{}", code - 0x70 + 1)),
        _ => return None,
    };
    Some(named.to_owned())
}

/// A command whose keys a person can change.
pub struct Remappable {
    /// Its name in the shortcuts file.
    pub name: &'static str,
    pub label: &'static str,
    pub shortcut: BrowserShortcut,
    /// Its default keys, with `{p}` for Command on the Mac and Control elsewhere.
    pub keys: &'static str,
    /// The keymap context its default binding has.
    pub context: Option<&'static str>,
}

const fn remappable(
    name: &'static str,
    label: &'static str,
    shortcut: BrowserShortcut,
    keys: &'static str,
    context: Option<&'static str>,
) -> Remappable {
    Remappable {
        name,
        label,
        shortcut,
        keys,
        context,
    }
}

pub const REMAPPABLE: [Remappable; 17] = [
    remappable("new-tab", "New Tab", BrowserShortcut::NewTab, "{p}-t", None),
    remappable(
        "new-window",
        "New Window",
        BrowserShortcut::NewWindow,
        "{p}-n",
        Some("Browser"),
    ),
    remappable(
        "new-private-window",
        "New Private Window",
        BrowserShortcut::Incognito,
        "{p}-shift-n",
        None,
    ),
    remappable(
        "close-tab",
        "Close Tab",
        BrowserShortcut::CloseTab,
        "{p}-w",
        None,
    ),
    remappable(
        "close-window",
        "Close Window",
        BrowserShortcut::CloseWindow,
        "{p}-shift-w",
        None,
    ),
    remappable(
        "reopen-tab",
        "Reopen Closed Tab",
        BrowserShortcut::ReopenTab,
        "{p}-shift-t",
        None,
    ),
    remappable(
        "search-tabs",
        "Search Tabs",
        BrowserShortcut::SearchTabs,
        "{p}-shift-a",
        None,
    ),
    remappable(
        "find",
        "Find in Page",
        BrowserShortcut::Find,
        "{p}-f",
        Some("Browser"),
    ),
    remappable(
        "hard-reload",
        "Reload Ignoring Cache",
        BrowserShortcut::HardReload,
        "{p}-shift-r",
        None,
    ),
    remappable(
        "bookmark",
        "Bookmark Page",
        BrowserShortcut::Bookmark,
        "{p}-d",
        None,
    ),
    remappable(
        "bookmark-all",
        "Bookmark All Tabs",
        BrowserShortcut::BookmarkAllTabs,
        "{p}-shift-d",
        None,
    ),
    remappable(
        "bookmarks-bar",
        "Show Bookmarks Bar",
        BrowserShortcut::BookmarksBar,
        "{p}-shift-b",
        None,
    ),
    remappable(
        "history",
        "History",
        BrowserShortcut::History,
        "{p}-y",
        None,
    ),
    remappable(
        "copy-address",
        "Copy Page Address",
        BrowserShortcut::CopyAddress,
        "{p}-shift-c",
        None,
    ),
    remappable(
        "settings",
        "Settings",
        BrowserShortcut::Settings,
        "{p}-,",
        None,
    ),
    remappable(
        "agent-panel",
        "Sid Panel",
        BrowserShortcut::AgentPanel,
        "{p}-k",
        None,
    ),
    remappable(
        "print",
        "Print",
        BrowserShortcut::Print,
        "{p}-p",
        Some("Browser"),
    ),
];

impl Remappable {
    /// Its default keys on this platform.
    pub fn default_keys(&self, mac: bool) -> String {
        self.keys.replace("{p}", if mac { "cmd" } else { "ctrl" })
    }
}

mod reserved;

pub use reserved::{RESERVED, Reserved, taken_by, taken_keys};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_read_as_page_key_events_carry_them() {
        assert_eq!(
            KeyChord::parse("cmd-shift-y"),
            Some(KeyChord {
                code: 0x59,
                command: true,
                control: false,
                alt: false,
                shift: true,
            })
        );
        assert_eq!(KeyChord::parse("ctrl-,").unwrap().code, 0xbc);
        assert_eq!(KeyChord::parse("alt--").unwrap().code, 0xbd);
        assert_eq!(KeyChord::parse("f6").unwrap().code, 0x75);
        assert_eq!(KeyChord::parse("ctrl-9").unwrap().code, 0x39);
    }

    #[test]
    fn a_chord_never_takes_plain_typing() {
        assert!(KeyChord::parse("y").is_none());
        assert!(KeyChord::parse("shift-y").is_none());
        assert!(KeyChord::parse("hyper-y").is_none());
        assert!(KeyChord::parse("cmd-").is_none());
    }

    #[test]
    fn every_default_reads_on_both_platforms() {
        for command in &REMAPPABLE {
            for mac in [true, false] {
                assert!(
                    KeyChord::parse(&command.default_keys(mac)).is_some(),
                    "{}",
                    command.name
                );
            }
        }
    }

    #[test]
    fn chords_write_one_way_and_read_back() {
        for text in [
            "cmd-shift-y",
            "ctrl-alt-5",
            "f6",
            "alt--",
            "ctrl-,",
            "cmd-pageup",
            "ctrl-\\",
        ] {
            let chord = KeyChord::parse(text).unwrap();
            let written = chord.canonical().unwrap();
            assert_eq!(KeyChord::parse(&written), Some(chord), "{text}");
        }
        assert_eq!(
            KeyChord::parse("shift-cmd-Y").unwrap().canonical().unwrap(),
            "shift-cmd-y"
        );
        assert_eq!(
            KeyChord::parse("cmd-shift-y").unwrap().canonical(),
            KeyChord::parse("shift-cmd-y").unwrap().canonical()
        );
    }
}
