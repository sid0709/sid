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

/// Sets a command's keys, or its default when `keys` is empty. Takes effect at the next
/// launch.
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
    use super::valid;

    #[test]
    fn only_known_commands_and_real_chords_are_kept() {
        assert!(valid("new-tab", "cmd-shift-y"));
        assert!(!valid("quit", "cmd-shift-y"));
        assert!(!valid("new-tab", "y"));
    }
}
