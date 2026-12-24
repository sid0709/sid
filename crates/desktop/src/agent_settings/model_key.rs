//! The model key, typed in the app. It is the person's own key for their own provider, checked
//! with that provider once and kept in the system's credential store (`key_store`). Here is what a
//! key is, and how the lines of a `.env` that holds one are read and written. Nothing passes
//! through a server of Sid's.

use std::{
    fs,
    io::{self, Write as _},
    path::{Path, PathBuf},
    time::Duration,
};

use zeroize::Zeroizing;

/// A provider the agent can run on: OpenRouter when its key is there, else OpenAI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum KeyProvider {
    OpenRouter,
    OpenAi,
}

impl KeyProvider {
    pub(crate) const ALL: [Self; 2] = [Self::OpenRouter, Self::OpenAi];

    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::OpenRouter => "openrouter",
            Self::OpenAi => "openai",
        }
    }

    pub(crate) fn from_key(value: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|provider| provider.key() == value)
    }

    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::OpenRouter => "OpenRouter",
            Self::OpenAi => "OpenAI",
        }
    }

    /// The name of its line in `.env`.
    pub(crate) fn variable(self) -> &'static str {
        match self {
            Self::OpenRouter => "OPENROUTER_API_KEY",
            Self::OpenAi => "OPENAI_API_KEY",
        }
    }

    /// Where a key is checked: a call that costs nothing.
    fn check_url(self) -> &'static str {
        match self {
            Self::OpenRouter => "https://openrouter.ai/api/v1/key",
            Self::OpenAi => "https://api.openai.com/v1/models",
        }
    }

    /// Where the person makes a key.
    pub(crate) fn keys_page(self) -> &'static str {
        match self {
            Self::OpenRouter => "https://openrouter.ai/keys",
            Self::OpenAi => "https://platform.openai.com/api-keys",
        }
    }
}

/// The keys kept: a `.env` file's, the credential store's, or both together.
#[derive(Clone, Default)]
pub(crate) struct Kept {
    openrouter: Option<Zeroizing<String>>,
    openai: Option<Zeroizing<String>>,
}

impl Kept {
    pub(crate) fn get(&self, provider: KeyProvider) -> Option<&str> {
        match provider {
            KeyProvider::OpenRouter => self.openrouter.as_ref(),
            KeyProvider::OpenAi => self.openai.as_ref(),
        }
        .map(|key| key.as_str())
    }

    pub(super) fn set(&mut self, provider: KeyProvider, key: Option<Zeroizing<String>>) {
        match provider {
            KeyProvider::OpenRouter => self.openrouter = key,
            KeyProvider::OpenAi => self.openai = key,
        }
    }

    /// These keys, and `other`'s for a provider these have none of.
    pub(super) fn or(self, other: &Kept) -> Kept {
        Kept {
            openrouter: self.openrouter.or_else(|| other.openrouter.clone()),
            openai: self.openai.or_else(|| other.openai.clone()),
        }
    }

    /// The provider whose key the agent runs on: OpenRouter's when it is there, else OpenAI's.
    pub(crate) fn in_use(&self) -> Option<KeyProvider> {
        KeyProvider::ALL
            .into_iter()
            .find(|provider| self.get(*provider).is_some())
    }
}

/// The keys `file` holds. A file that is not there or cannot be read holds none.
pub(crate) fn kept(file: &Path) -> Kept {
    let Ok(text) = fs::read_to_string(file).map(Zeroizing::new) else {
        return Kept::default();
    };
    let value = |provider: KeyProvider| {
        value_of(provider.variable(), &text).map(|value| Zeroizing::new(value.to_owned()))
    };
    Kept {
        openrouter: value(KeyProvider::OpenRouter),
        openai: value(KeyProvider::OpenAi),
    }
}

/// A key's value in a `.env` text. The line is `NAME=value` or `export NAME=value`, with spaces
/// round the name and quotes round the value taken off. A comment, or a line with no value, is no
/// key.
fn value_of<'a>(variable: &str, text: &'a str) -> Option<&'a str> {
    text.lines()
        .filter_map(entry)
        .filter(|(name, _)| *name == variable)
        .map(|(_, value)| value.trim().trim_matches(['"', '\'']).trim())
        .find(|value| !value.is_empty())
}

/// The `.env` text with `variable` set to `value` (or taken out, with none), every other line as
/// it was.
fn with_setting(text: &str, variable: &str, value: Option<&str>) -> Zeroizing<String> {
    let mut lines: Vec<&str> = text.split('\n').collect();
    // A file that ends with a new line splits into a last empty piece, which is not a line.
    if lines.last() == Some(&"") {
        lines.pop();
    }
    lines.retain(|line| entry(line).is_none_or(|(name, _)| name != variable));
    let mut written = Zeroizing::new(String::new());
    for line in lines {
        written.push_str(line);
        written.push('\n');
    }
    if let Some(value) = value {
        written.push_str(variable);
        written.push('=');
        written.push_str(value);
        written.push('\n');
    }
    written
}

/// A line's name and its value as written, with `export ` and the spaces round the name taken
/// off. A blank line, a comment or a line with no `=` has none.
fn entry(line: &str) -> Option<(&str, &str)> {
    let line = line.trim();
    if line.starts_with('#') {
        return None;
    }
    let (name, value) = line.split_once('=')?;
    let name = name.trim();
    let name = name.strip_prefix("export ").map_or(name, str::trim);
    (!name.is_empty()).then_some((name, value))
}

/// A key as it may be shown: its first six characters and its last four, or dots for a short one.
pub(crate) fn masked(key: &str) -> String {
    let characters: Vec<char> = key.chars().collect();
    if characters.len() <= 12 {
        return "•".repeat(characters.len());
    }
    let head: String = characters[..6].iter().collect();
    let tail: String = characters[characters.len() - 4..].iter().collect();
    format!("{head}…{tail}")
}

/// Asks the provider whether the key works: one call that costs nothing, and nothing else is
/// sent. An error says why it was not kept.
pub(crate) fn check(key: &str, provider: KeyProvider) -> Result<(), String> {
    let title = provider.title();
    let http: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        .max_redirects(0)
        .max_redirects_will_error(false)
        .http_status_as_error(false)
        .build()
        .into();
    let authorization = Zeroizing::new(format!("Bearer {key}"));
    match http
        .get(provider.check_url())
        .header("Authorization", authorization.as_str())
        .header("Cache-Control", "no-cache")
        .call()
    {
        Ok(response) => verdict(provider, response.status().as_u16()),
        Err(error) => Err(format!(
            "{title} could not be reached ({error}), so the key was not kept."
        )),
    }
}

fn verdict(provider: KeyProvider, status: u16) -> Result<(), String> {
    let title = provider.title();
    match status {
        200..=299 => Ok(()),
        401 | 403 => Err(format!(
            "{title} does not take this key, so it was not kept."
        )),
        status => Err(format!(
            "{title} answered {status}, so the key was not kept. Try again in a moment."
        )),
    }
}

/// Writes `key` as `provider`'s line of `.env`, every other line kept; none takes the line out.
/// Sid itself only takes lines out: a key it keeps goes to the credential store.
/// A file that is there but cannot be read is not written over. The file is this user's alone; it
/// is written whole to a new file beside it, then put in its place in one step. A link is
/// followed, so the file it points to is the one written.
pub(crate) fn keep(key: Option<&str>, provider: KeyProvider, file: &Path) -> io::Result<()> {
    let target = resolved(file)?;
    let folder = target
        .parent()
        .ok_or_else(|| io::Error::other("the file has no folder"))?;
    fs::create_dir_all(folder)?;
    let old = match fs::read_to_string(&target) {
        Ok(text) => Zeroizing::new(text),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Zeroizing::default(),
        Err(error) => return Err(error),
    };
    let data = with_setting(&old, provider.variable(), key);
    // A temporary file is made for this user alone (0600).
    let mut written = tempfile::Builder::new()
        .prefix(".env.")
        .suffix(".tmp")
        .tempfile_in(folder)?;
    written.write_all(data.as_bytes())?;
    written.as_file().sync_all()?;
    written.persist(&target)?;
    Ok(())
}

fn resolved(file: &Path) -> io::Result<PathBuf> {
    let mut path = file.to_path_buf();
    for _ in 0..32 {
        let Ok(link) = fs::read_link(&path) else {
            return Ok(path);
        };
        path = match path.parent() {
            Some(parent) => parent.join(link),
            None => link,
        };
    }
    Err(io::Error::other("too many links"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_is_read_as_the_runs_read_it() {
        let text = "# OPENROUTER_API_KEY=commented\n  export OPENROUTER_API_KEY = \"sk-or-1\" \n\
                    OPENAI_API_KEY=\nOPENAI_API_KEY='sk-2'\r\n";
        assert_eq!(value_of("OPENROUTER_API_KEY", text), Some("sk-or-1"));
        assert_eq!(value_of("OPENAI_API_KEY", text), Some("sk-2"));
        assert_eq!(value_of("OTHER", text), None);
    }

    #[test]
    fn setting_a_key_keeps_every_other_line() {
        let text = "# mine\nexport OPENROUTER_API_KEY=old\nOTHER=1\n";
        assert_eq!(
            with_setting(text, "OPENROUTER_API_KEY", Some("new")).as_str(),
            "# mine\nOTHER=1\nOPENROUTER_API_KEY=new\n"
        );
        assert_eq!(
            with_setting(text, "OPENROUTER_API_KEY", None).as_str(),
            "# mine\nOTHER=1\n"
        );
        assert_eq!(with_setting("A=1", "A", None).as_str(), "");
        assert_eq!(with_setting("", "A", Some("2")).as_str(), "A=2\n");
    }

    #[test]
    fn keys_are_shown_masked_and_the_provider_in_use_is_openrouter_first() {
        assert_eq!(masked("sk-or-v1-abcdefbeef"), "sk-or-…beef");
        assert_eq!(masked("short"), "•••••");
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("data").join(".env");
        assert!(kept(&file).in_use().is_none());
        keep(Some("sk-openai"), KeyProvider::OpenAi, &file).unwrap();
        assert_eq!(kept(&file).in_use(), Some(KeyProvider::OpenAi));
        keep(Some("sk-openrouter"), KeyProvider::OpenRouter, &file).unwrap();
        assert_eq!(kept(&file).in_use(), Some(KeyProvider::OpenRouter));
        keep(None, KeyProvider::OpenRouter, &file).unwrap();
        assert_eq!(kept(&file).get(KeyProvider::OpenAi), Some("sk-openai"));
        assert_eq!(kept(&file).get(KeyProvider::OpenRouter), None);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            assert_eq!(
                fs::metadata(&file).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_linked_file_is_written_where_it_points() {
        let temp = tempfile::tempdir().unwrap();
        let real = temp.path().join("real.env");
        let link = temp.path().join(".env");
        std::os::unix::fs::symlink("real.env", &link).unwrap();
        keep(Some("sk-linked-key"), KeyProvider::OpenAi, &link).unwrap();
        assert!(
            fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(kept(&real).get(KeyProvider::OpenAi), Some("sk-linked-key"));
    }

    #[test]
    fn a_refused_key_says_why() {
        assert!(verdict(KeyProvider::OpenRouter, 204).is_ok());
        assert_eq!(
            verdict(KeyProvider::OpenRouter, 401).unwrap_err(),
            "OpenRouter does not take this key, so it was not kept."
        );
        assert_eq!(
            verdict(KeyProvider::OpenAi, 500).unwrap_err(),
            "OpenAI answered 500, so the key was not kept. Try again in a moment."
        );
    }
}
