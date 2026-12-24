//! What an earlier Sid kept of the agent: models in a profile, and keys and a model in
//! `agent.toml`.

use std::{
    env, fs,
    path::{Path, PathBuf},
};

use browser_core::{AgentSettings, DEFAULT_AGENT_MODEL, model_id};
use serde::Deserialize;
use zeroize::Zeroizing;

use super::model_key::{self, KeyProvider};

#[derive(Default, Deserialize)]
pub(super) struct Earlier {
    #[serde(default, alias = "OPENROUTER_API_KEY", deserialize_with = "secret")]
    openrouter_api_key: Option<Zeroizing<String>>,
    #[serde(default, alias = "OPENAI_API_KEY", deserialize_with = "secret")]
    openai_api_key: Option<Zeroizing<String>>,
    #[serde(alias = "SID_AGENT_MODEL")]
    sid_agent_model: Option<String>,
    provider: Option<String>,
}

impl Earlier {
    /// The `agent.toml` an earlier Sid read: in the working directory, beside the checkout the
    /// app was built in, or in the data folder.
    pub(super) fn find(root: &Path) -> Option<Self> {
        let working = env::current_dir()
            .ok()
            .map(|folder| folder.join("agent.toml"));
        let checkout = env::current_exe().ok().and_then(|executable| {
            executable
                .ancestors()
                .skip(1)
                .find(|folder| {
                    folder.join("Cargo.toml").is_file() && folder.join("agent.toml").is_file()
                })
                .map(|folder| folder.join("agent.toml"))
        });
        Self::first(
            working
                .into_iter()
                .chain(checkout)
                .chain([root.join("agent.toml")]),
        )
    }

    fn first(files: impl IntoIterator<Item = PathBuf>) -> Option<Self> {
        let text = files
            .into_iter()
            .find_map(|file| fs::read_to_string(file).ok())
            .map(Zeroizing::new)?;
        // A diagnostic of the parser could quote a line with a key, so none is printed.
        toml::from_str(&text).ok()
    }

    /// The keys to move into `.env`. An explicit choice of OpenAI moves only OpenAI's key, since a
    /// key of OpenRouter's would be used before it.
    fn keys(&self) -> Vec<(KeyProvider, &str)> {
        let openai = key(&self.openai_api_key);
        let openrouter = key(&self.openrouter_api_key)
            .filter(|_| openai.is_none() || self.provider.as_deref() != Some("openai"));
        openrouter
            .map(|key| (KeyProvider::OpenRouter, key))
            .into_iter()
            .chain(openai.map(|key| (KeyProvider::OpenAi, key)))
            .collect()
    }

    /// Writes the keys into `.env` when Sid has none of its own yet; `KeyStore` takes them from there.
    pub(super) fn move_keys(&self, env_file: &Path) {
        if env_file.exists() {
            return;
        }
        for (provider, key) in self.keys() {
            if let Err(error) = model_key::keep(Some(key), provider, env_file) {
                eprintln!("Sid: could not move a model key into .env: {error}");
            }
        }
    }
}

/// A key as it may be written into a line of `.env`: no spaces or control characters.
fn key(value: &Option<Zeroizing<String>>) -> Option<&str> {
    value
        .as_ref()
        .map(|key| key.trim())
        .filter(|key| !key.is_empty() && key.chars().all(|c| c.is_ascii_graphic()))
}

fn secret<'de, D: serde::Deserializer<'de>>(
    value: D,
) -> Result<Option<Zeroizing<String>>, D::Error> {
    Option::<String>::deserialize(value).map(|value| value.map(Zeroizing::new))
}

/// The settings of the first launch that keeps them for the whole app: what the last used profile
/// chose, and the model of `agent.toml` when it chose none to drive the page.
pub(super) fn first_settings(
    root: &Path,
    last_used: u64,
    earlier: Option<&Earlier>,
) -> AgentSettings {
    let profile = |id: u64| {
        let folder = if id == 0 {
            root.to_path_buf()
        } else {
            root.join("profiles").join(id.to_string())
        };
        AgentSettings::from_earlier_profile(&folder.join("browser.json")).unwrap_or_else(|error| {
            eprintln!("Sid: could not read the agent settings of a profile: {error}");
            None
        })
    };
    let mut settings = profile(last_used)
        .or_else(|| (last_used != 0).then(|| profile(0)).flatten())
        .unwrap_or_else(|| AgentSettings {
            driving: String::new(),
            ..AgentSettings::default()
        });
    if model_id(&settings.driving).is_none() {
        settings.driving = earlier
            .and_then(|earlier| earlier.sid_agent_model.as_deref().and_then(model_id))
            .unwrap_or(DEFAULT_AGENT_MODEL)
            .to_owned();
    }
    settings
}

#[cfg(test)]
mod tests {
    use super::*;

    fn earlier(text: &str) -> Earlier {
        toml::from_str(text).unwrap()
    }

    #[test]
    fn keys_and_the_model_of_agent_toml_are_taken_over_once() {
        let temp = tempfile::tempdir().unwrap();
        let env = temp.path().join(".env");
        let old = earlier(
            "openrouter_api_key = \"sk-or-old\"\nopenai_api_key = \"\"\n\
             sid_agent_model = \"anthropic/claude\"\nprovider = \"openrouter\"",
        );
        old.move_keys(&env);
        assert_eq!(
            model_key::kept(&env).get(KeyProvider::OpenRouter),
            Some("sk-or-old")
        );
        model_key::keep(None, KeyProvider::OpenRouter, &env).unwrap();
        old.move_keys(&env);
        assert!(model_key::kept(&env).in_use().is_none());
        let settings = first_settings(temp.path(), 0, Some(&old));
        assert_eq!(settings.driving, "anthropic/claude");
        assert_eq!(
            first_settings(temp.path(), 0, None).driving,
            DEFAULT_AGENT_MODEL
        );
    }

    #[test]
    fn an_explicit_openai_choice_keeps_openai_in_use() {
        let old =
            earlier("OPENROUTER_API_KEY = \"a\"\nOPENAI_API_KEY = \"b\"\nprovider = \"openai\"");
        assert_eq!(old.keys(), [(KeyProvider::OpenAi, "b")]);
        let both = earlier("openrouter_api_key = \"a\"\nopenai_api_key = \"b\"");
        assert_eq!(
            both.keys(),
            [(KeyProvider::OpenRouter, "a"), (KeyProvider::OpenAi, "b")]
        );
    }

    #[test]
    fn the_last_used_profile_chooses_before_the_first() {
        let temp = tempfile::tempdir().unwrap();
        let write = |folder: &Path, model: &str| {
            fs::create_dir_all(folder).unwrap();
            fs::write(
                folder.join("browser.json"),
                format!(r#"{{"preferences":{{"agent_model":"{model}"}}}}"#),
            )
            .unwrap();
        };
        write(temp.path(), "first/model");
        assert_eq!(first_settings(temp.path(), 3, None).driving, "first/model");
        write(&temp.path().join("profiles").join("3"), "third/model");
        assert_eq!(first_settings(temp.path(), 3, None).driving, "third/model");
    }
}
