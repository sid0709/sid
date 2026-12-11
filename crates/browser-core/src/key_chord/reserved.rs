use std::collections::BTreeMap;

use super::{KeyChord, REMAPPABLE};

/// A key Sid keeps for something that cannot be changed: a person's own choice may not take it.
pub struct Reserved {
    pub label: &'static str,
    /// Its keys, with `{p}` for Command on the Mac and Control elsewhere.
    pub keys: &'static str,
    /// `Some(true)` on the Mac only, `Some(false)` on the other systems only.
    pub mac: Option<bool>,
}

const fn reserved(label: &'static str, keys: &'static str, mac: Option<bool>) -> Reserved {
    Reserved { label, keys, mac }
}

/// The keys of Sid's keymap (`desktop/src/keymap.rs`) and of editing that no setting changes.
pub const RESERVED: [Reserved; 42] = [
    reserved("Back", "alt-left", None),
    reserved("Forward", "alt-right", None),
    reserved("Back", "cmd-[", Some(true)),
    reserved("Forward", "cmd-]", Some(true)),
    reserved("Reload", "{p}-r", None),
    reserved("Reload", "f5", Some(false)),
    reserved("Reload Ignoring Cache", "ctrl-f5", Some(false)),
    reserved("Focus the address bar", "{p}-l", None),
    reserved("Fill the page", "{p}-shift-j", None),
    reserved("Lasso", "{p}-shift-l", None),
    reserved("Ask About Selection", "{p}-shift-e", None),
    reserved("Zoom In", "{p}-=", None),
    reserved("Zoom Out", "{p}--", None),
    reserved("Actual Size", "{p}-0", None),
    reserved("Next Tab", "ctrl-tab", None),
    reserved("Previous Tab", "ctrl-shift-tab", None),
    reserved("Quit", "{p}-q", None),
    reserved("Task Manager", "shift-escape", None),
    reserved("Caret browsing", "f7", None),
    reserved(
        "Show Tabs Vertically or Horizontally",
        "ctrl-cmd-s",
        Some(true),
    ),
    reserved(
        "Show Tabs Vertically or Horizontally",
        "ctrl-shift-s",
        Some(false),
    ),
    reserved("Developer Tools", "alt-cmd-i", Some(true)),
    reserved("JavaScript Console", "alt-cmd-j", Some(true)),
    reserved("Inspect Elements", "alt-cmd-c", Some(true)),
    reserved("View Page Source", "alt-cmd-u", Some(true)),
    reserved("View Page Source", "ctrl-u", Some(false)),
    reserved("Developer Tools", "f12", Some(false)),
    reserved("Developer Tools", "ctrl-shift-i", Some(false)),
    reserved("Cut", "{p}-x", None),
    reserved("Copy", "{p}-c", None),
    reserved("Paste", "{p}-v", None),
    reserved("Select All", "{p}-a", None),
    reserved("Undo", "{p}-z", None),
    reserved("Go to Tab", "{p}-1", None),
    reserved("Go to Tab", "{p}-2", None),
    reserved("Go to Tab", "{p}-3", None),
    reserved("Go to Tab", "{p}-4", None),
    reserved("Go to Tab", "{p}-5", None),
    reserved("Go to Tab", "{p}-6", None),
    reserved("Go to Tab", "{p}-7", None),
    reserved("Go to Tab", "{p}-8", None),
    reserved("Go to Tab", "{p}-9", None),
];

impl Reserved {
    fn keys(&self, mac: bool) -> String {
        self.keys.replace("{p}", if mac { "cmd" } else { "ctrl" })
    }
}

/// Every chord that is taken on this system, by `canonical` text: the label of what has it and,
/// for a command whose keys can change, its name. `chosen` is the person's keys by command name;
/// a command with no entry has its default keys.
pub fn taken_keys(
    chosen: &BTreeMap<String, String>,
    mac: bool,
) -> Vec<(String, &'static str, Option<&'static str>)> {
    let mut taken = Vec::new();
    for command in &REMAPPABLE {
        let keys = chosen
            .get(command.name)
            .cloned()
            .unwrap_or_else(|| command.default_keys(mac));
        if let Some(text) = KeyChord::parse(&keys).and_then(|chord| chord.canonical()) {
            taken.push((text, command.label, Some(command.name)));
        }
    }
    for key in RESERVED
        .iter()
        .filter(|key| key.mac.is_none_or(|only| only == mac))
    {
        if let Some(text) = KeyChord::parse_any(&key.keys(mac)).and_then(|chord| chord.canonical())
        {
            taken.push((text, key.label, None));
        }
    }
    taken
}

/// The label of what already has `keys` when command `name` is given them, or None when nothing
/// does. A command's own keys, and its default keys when they are the ones chosen, are free.
pub fn taken_by(
    name: &str,
    keys: &str,
    chosen: &BTreeMap<String, String>,
    mac: bool,
) -> Option<&'static str> {
    let wanted = KeyChord::parse(keys)?.canonical()?;
    taken_keys(chosen, mac)
        .into_iter()
        .find(|(text, _, command)| *text == wanted && *command != Some(name))
        .map(|(_, label, _)| label)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_keys_sid_keeps_all_read_and_are_not_changeable_ones_defaults() {
        let none = BTreeMap::new();
        for mac in [true, false] {
            for key in &RESERVED {
                assert!(
                    KeyChord::parse_any(&key.keys(mac)).is_some(),
                    "{}",
                    key.keys
                );
            }
            let taken = taken_keys(&none, mac);
            for command in &REMAPPABLE {
                let default = KeyChord::parse(&command.default_keys(mac))
                    .unwrap()
                    .canonical()
                    .unwrap();
                let owners: Vec<_> = taken.iter().filter(|(text, ..)| *text == default).collect();
                assert_eq!(owners.len(), 1, "{} shares its default keys", command.name);
            }
        }
    }

    #[test]
    fn a_chord_that_belongs_to_another_command_is_named() {
        let mut chosen = BTreeMap::new();
        // Another changeable command's default, a key of Sid's, a key of editing.
        assert_eq!(
            taken_by("close-tab", "cmd-t", &chosen, true),
            Some("New Tab")
        );
        assert_eq!(
            taken_by("close-tab", "cmd-l", &chosen, true),
            Some("Focus the address bar")
        );
        assert_eq!(
            taken_by("close-tab", "ctrl-c", &chosen, false),
            Some("Copy")
        );
        // Its own keys and its default are not a conflict, and nor are keys no one has.
        assert_eq!(taken_by("new-tab", "cmd-t", &chosen, true), None);
        assert_eq!(taken_by("new-tab", "cmd-shift-y", &chosen, true), None);
        // A default that was moved away is free; the keys it moved to are not.
        chosen.insert("new-tab".into(), "cmd-shift-y".into());
        assert_eq!(taken_by("close-tab", "cmd-t", &chosen, true), None);
        assert_eq!(
            taken_by("close-tab", "shift-cmd-y", &chosen, true),
            Some("New Tab")
        );
        // The Mac's own keys do not bind the other systems.
        assert_eq!(taken_by("close-tab", "alt-cmd-i", &chosen, false), None);
        assert_eq!(
            taken_by("close-tab", "alt-cmd-i", &chosen, true),
            Some("Developer Tools")
        );
    }
}
