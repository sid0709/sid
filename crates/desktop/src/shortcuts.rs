//! The person's own keys for the browser's main commands, kept in `shortcuts.json` beside the
//! other app settings and read at launch: the keymap binds them in place of the defaults, and
//! the engine maps them in pages.

use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock, PoisonError},
};

use browser_core::{BrowserShortcut, KeyChord, REMAPPABLE};

struct Shortcuts {
    path: PathBuf,
    /// Command name → keys.
    keys: BTreeMap<String, String>,
}

static SHORTCUTS: OnceLock<Mutex<Shortcuts>> = OnceLock::new();

fn shortcuts() -> Option<std::sync::MutexGuard<'static, Shortcuts>> {
    SHORTCUTS
        .get()
        .map(|shortcuts| shortcuts.lock().unwrap_or_else(PoisonError::into_inner))
}

/// Reads the file at launch. A missing or unreadable file means the defaults.
pub(crate) fn load(root: &Path) {
    let path = root.join("shortcuts.json");
    let keys: BTreeMap<String, String> = fs::read(&path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    let keys = keys
        .into_iter()
        .filter(|(name, keys)| valid(name, keys))
        .collect();
    let _ = SHORTCUTS.set(Mutex::new(Shortcuts { path, keys }));
}

fn valid(name: &str, keys: &str) -> bool {
    REMAPPABLE.iter().any(|command| command.name == name) && KeyChord::parse(keys).is_some()
}

/// The person's keys, by command name.
pub(crate) fn current() -> BTreeMap<String, String> {
    shortcuts()
        .map(|shortcuts| shortcuts.keys.clone())
        .unwrap_or_default()
}

/// Sets a command's keys, or its default when `keys` is empty. The caller makes the change take
/// effect (`apply`).
pub(crate) fn set(name: &str, keys: &str) -> Result<(), String> {
    let keys = keys.trim().to_ascii_lowercase();
    if !keys.is_empty() && !valid(name, &keys) {
        return Err(format!(
            "“{keys}” is not a shortcut Sid can use: write modifiers and a key, such as cmd-shift-y or ctrl-alt-5."
        ));
    }
    let Some(mut shortcuts) = shortcuts() else {
        return Err("Shortcuts are not loaded.".into());
    };
    if !keys.is_empty()
        && let Some(label) =
            browser_core::taken_by(name, &keys, &shortcuts.keys, cfg!(target_os = "macos"))
    {
        return Err(crate::locale::phrase(
            "“{}” is already used by {}.",
            &[&keys, &crate::locale::t(label)],
        ));
    }
    if keys.is_empty() {
        shortcuts.keys.remove(name);
    } else {
        shortcuts.keys.insert(name.to_owned(), keys);
    }
    save(&shortcuts).map_err(|error| format!("The shortcuts could not be saved: {error}"))
}

pub(crate) fn reset() -> Result<(), String> {
    let Some(mut shortcuts) = shortcuts() else {
        return Ok(());
    };
    shortcuts.keys.clear();
    save(&shortcuts).map_err(|error| format!("The shortcuts could not be saved: {error}"))
}

fn save(shortcuts: &Shortcuts) -> io::Result<()> {
    let text = serde_json::to_vec_pretty(&shortcuts.keys).map_err(io::Error::other)?;
    let temporary = shortcuts.path.with_extension("json.tmp");
    fs::write(&temporary, text)?;
    fs::rename(&temporary, &shortcuts.path)
}

/// Makes the person's keys take effect now, after they changed from `before`: in Sid's windows
/// (the keymap, and the keys the menu bar shows) and in pages (the engine).
pub(crate) fn apply(before: &BTreeMap<String, String>, cx: &mut gpui::App) {
    cx.bind_keys(rebinding(before, &current(), cfg!(target_os = "macos")));
    crate::keymap::set_menus(cx);
    engine_cef::set_custom_shortcuts(engine_overrides());
}

/// The bindings that turn the keys `before` into the keys `now`, laid over what is bound: gpui's
/// keymap lets the binding added last win for the same keys in the same place, and a `NoAction`
/// one silences those before it. The keys a command left do nothing, the keys it took run it, and
/// a command given back its default keys answers them again. Nothing has to be unbound.
fn rebinding(
    before: &BTreeMap<String, String>,
    now: &BTreeMap<String, String>,
    mac: bool,
) -> Vec<gpui::KeyBinding> {
    let mut bindings = Vec::new();
    for command in &REMAPPABLE {
        let (old, new) = (before.get(command.name), now.get(command.name));
        if old == new {
            continue;
        }
        let context = command.context.map(|context| {
            std::rc::Rc::new(
                gpui::KeyBindingContextPredicate::parse(context)
                    .expect("keymap contexts are written to parse"),
            )
        });
        let bind = |keys: &str, action: Box<dyn gpui::Action>| {
            gpui::KeyBinding::load(
                keys,
                action,
                context.clone(),
                false,
                None,
                &gpui::DummyKeyboardMapper,
            )
            .ok()
        };
        if let Some(old) = old {
            bindings.extend(bind(old, Box::new(gpui::NoAction)));
        }
        let action = crate::keymap::action_for(command.shortcut);
        match new {
            Some(new) => {
                bindings.extend(bind(&command.default_keys(mac), Box::new(gpui::NoAction)));
                bindings.extend(bind(new, action));
            }
            None => bindings.extend(bind(&command.default_keys(mac), action)),
        }
    }
    bindings
}

/// The changed commands with their keys, for pages.
pub(crate) fn engine_overrides() -> Vec<(KeyChord, BrowserShortcut)> {
    let keys = current();
    REMAPPABLE
        .iter()
        .filter_map(|command| {
            let chord = KeyChord::parse(keys.get(command.name)?)?;
            Some((chord, command.shortcut))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::{rebinding, valid};

    fn keys(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(name, keys)| ((*name).to_owned(), (*keys).to_owned()))
            .collect()
    }

    fn written(bindings: &[gpui::KeyBinding]) -> Vec<(String, bool)> {
        bindings
            .iter()
            .map(|binding| {
                let keys = binding
                    .keystrokes()
                    .iter()
                    .map(|keystroke| keystroke.unparse())
                    .collect::<Vec<_>>()
                    .join(" ");
                (keys, gpui::is_no_action(binding.action()))
            })
            .collect()
    }

    #[test]
    fn a_change_silences_the_keys_left_and_binds_the_keys_taken() {
        let none = BTreeMap::new();
        // New Tab moves from its default to ⇧⌘H: ⌘T does nothing, ⇧⌘H opens a tab.
        let moved = keys(&[("new-tab", "cmd-shift-h")]);
        assert_eq!(
            written(&rebinding(&none, &moved, true)),
            [
                ("cmd-t".to_owned(), true),
                ("cmd-shift-h".to_owned(), false)
            ]
        );
        // Then to ⇧⌘J: ⇧⌘H falls silent too.
        let again = keys(&[("new-tab", "cmd-shift-j")]);
        assert_eq!(
            written(&rebinding(&moved, &again, true)),
            [
                ("cmd-shift-h".to_owned(), true),
                ("cmd-t".to_owned(), true),
                ("cmd-shift-j".to_owned(), false)
            ]
        );
        // Back to the default: ⇧⌘J falls silent and ⌘T opens a tab again.
        assert_eq!(
            written(&rebinding(&again, &none, true)),
            [
                ("cmd-shift-j".to_owned(), true),
                ("cmd-t".to_owned(), false)
            ]
        );
        // Nothing changed, nothing bound.
        assert!(rebinding(&moved, &moved, true).is_empty());
    }

    #[test]
    fn only_known_commands_and_real_chords_are_kept() {
        assert!(valid("new-tab", "cmd-shift-y"));
        assert!(!valid("quit", "cmd-shift-y"));
        assert!(!valid("new-tab", "y"));
    }
}
