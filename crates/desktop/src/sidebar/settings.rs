use std::{
    env, fs,
    io::{self, Write as _},
    path::Path,
    time::Duration,
};

use serde::Deserialize;
use sid_harness::openrouter::{OpenRouter, UreqTransport};

mod credentials;
mod key_check;
pub(crate) use credentials::{Change, Credentials, update_credentials};

const TEMPLATE: &str = include_str!("../../../../copy.agent.toml");

#[derive(Deserialize)]
struct Settings {
    #[serde(alias = "OPENROUTER_API_KEY")]
    openrouter_api_key: Option<String>,
    #[serde(alias = "OPENAI_API_KEY")]
    openai_api_key: Option<String>,
    #[serde(alias = "SID_AGENT_MODEL")]
    sid_agent_model: Option<String>,
    provider: Option<Provider>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Provider {
    #[default]
    OpenRouter,
    OpenAi,
}

impl Provider {
    pub(crate) fn from_key(value: &str) -> Option<Self> {
        match value {
            "openrouter" => Some(Self::OpenRouter),
            "openai" => Some(Self::OpenAi),
            _ => None,
        }
    }

    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::OpenRouter => "openrouter",
            Self::OpenAi => "openai",
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::OpenRouter => "OpenRouter",
            Self::OpenAi => "OpenAI",
        }
    }

    fn field(self) -> &'static str {
        match self {
            Self::OpenRouter => "openrouter_api_key",
            Self::OpenAi => "openai_api_key",
        }
    }

    fn variable(self) -> &'static str {
        match self {
            Self::OpenRouter => "OPENROUTER_API_KEY",
            Self::OpenAi => "OPENAI_API_KEY",
        }
    }
}

pub(super) fn ensure_file(path: &Path) -> io::Result<()> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    match options.open(path) {
        Ok(mut file) => file.write_all(TEMPLATE.as_bytes()),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Ok(()),
        Err(error) => Err(error),
    }
}

#[derive(Clone)]
pub(super) struct ProviderConfig {
    pub provider: Provider,
    key: zeroize::Zeroizing<String>,
    default_model: String,
}

pub(super) fn provider_config(path: &Path) -> Result<ProviderConfig, String> {
    let settings = load(path)?;
    let openrouter = setting("OPENROUTER_API_KEY", settings.openrouter_api_key);
    let openai = setting("OPENAI_API_KEY", settings.openai_api_key);
    if openrouter.is_none() && openai.is_none() {
        return Err(format!(
            "Add an API key to {}. Agent Panel Settings reveals this file.",
            path.display()
        ));
    }

    let provider = settings.provider.unwrap_or(if openrouter.is_some() {
        Provider::OpenRouter
    } else {
        Provider::OpenAi
    });
    let (key, default_model) = match provider {
        Provider::OpenRouter => (openrouter, "openai/gpt-4.1-mini"),
        Provider::OpenAi => (openai, "gpt-4.1-mini"),
    };
    let key = key.ok_or_else(|| {
        format!(
            "Set {} in {} for the selected provider.",
            provider.field(),
            path.display()
        )
    })?;
    Ok(ProviderConfig {
        provider,
        key: zeroize::Zeroizing::new(key),
        default_model: setting("SID_AGENT_MODEL", settings.sid_agent_model)
            .unwrap_or_else(|| default_model.into()),
    })
}

impl ProviderConfig {
    pub fn model(&self, name: &str) -> OpenRouter {
        let (endpoint, reasoning) = match self.provider {
            Provider::OpenRouter => ("https://openrouter.ai/api/v1", "none"),
            Provider::OpenAi => ("https://api.openai.com/v1", ""),
        };
        let model = if name.is_empty() {
            &self.default_model
        } else {
            name
        };
        let transport = Box::new(UreqTransport::with_timeout(Duration::from_secs(45)));
        let client = OpenRouter::new(self.key.as_str(), model, endpoint, reasoning, transport);
        match self.provider {
            Provider::OpenRouter => client,
            Provider::OpenAi => client.for_openai(),
        }
    }

    pub fn bearer(&self) -> zeroize::Zeroizing<String> {
        zeroize::Zeroizing::new(format!("Bearer {}", self.key.as_str()))
    }
}

fn load(path: &Path) -> Result<Settings, String> {
    let text = fs::read_to_string(path)
        .or_else(|error| {
            if error.kind() != io::ErrorKind::NotFound {
                return Err(error);
            }
            ensure_file(path)?;
            fs::read_to_string(path)
        })
        .map_err(|error| format!("Could not read {}. {error}", path.display()))?;
    toml::from_str(&text).map_err(|error| {
        // TOML diagnostics can include the contents of a line with an API key.
        let line = error
            .span()
            .and_then(|span| text.as_bytes().get(..span.start));
        match line {
            Some(prefix) => {
                let number = prefix.iter().filter(|&&byte| byte == b'\n').count() + 1;
                format!("Invalid agent.toml on line {number}. Check the quotes and setting names.")
            }
            None => "Invalid agent.toml. Check the quotes and setting names.".into(),
        }
    })
}

fn setting(variable: &str, file_value: Option<String>) -> Option<String> {
    env::var(variable)
        .ok()
        .into_iter()
        .chain(file_value)
        .find(|value| !value.trim().is_empty())
        .map(|value| value.trim().to_owned())
}
