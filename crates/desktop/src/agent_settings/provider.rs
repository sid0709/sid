//! The provider a run calls: its key and the clients of its models.

use std::{env, path::Path};

use sid_harness::openrouter::{OpenRouter, Transport, UreqTransport};
use zeroize::Zeroizing;

use super::model_key::{self, Kept, KeyProvider};

#[derive(Clone)]
pub(crate) struct ProviderConfig {
    pub provider: KeyProvider,
    key: Zeroizing<String>,
    /// A model server of the person's own, which takes every call.
    server: Option<String>,
}

impl ProviderConfig {
    /// A key in the environment first, else in Sid's `.env`; OpenRouter's when there is one.
    pub(crate) fn find(env_file: &Path) -> Result<Self, String> {
        let kept = model_key::kept(env_file);
        Self::choose(&kept, |name| env::var(name).ok()).ok_or_else(|| {
            format!(
                "No model key found. Put OPENROUTER_API_KEY=... (or, without it, \
                 OPENAI_API_KEY=...) in {} (the app reads that file).",
                env_file.display()
            )
        })
    }

    fn choose(kept: &Kept, variable: impl Fn(&str) -> Option<String>) -> Option<Self> {
        KeyProvider::ALL.into_iter().find_map(|provider| {
            let key = variable(provider.variable())
                .map(Zeroizing::new)
                .map(|value| Zeroizing::new(value.trim().to_owned()))
                .filter(|value| !value.is_empty())
                .or_else(|| kept.get(provider).map(|key| Zeroizing::new(key.to_owned())))?;
            Some(Self {
                provider,
                key,
                server: None,
            })
        })
    }

    /// A model server of the person's own, spoken to as OpenAI's API is: Ollama, LM Studio,
    /// llama.cpp's server. A key, when it needs one, is read from `SID_LOCAL_MODEL_KEY`.
    pub(crate) fn local(address: &str) -> Result<Self, String> {
        let url = url::Url::parse(address.trim())
            .ok()
            .filter(|url| matches!(url.scheme(), "http" | "https") && url.host().is_some())
            .ok_or_else(|| {
                format!(
                    "The model server address “{}” is not a web address.",
                    address.trim()
                )
            })?;
        let key = env::var("SID_LOCAL_MODEL_KEY")
            .ok()
            .map(|key| key.trim().to_owned())
            .filter(|key| !key.is_empty())
            .unwrap_or_else(|| "local".into());
        Ok(Self {
            provider: KeyProvider::OpenAi,
            key: Zeroizing::new(key),
            server: Some(url.as_str().trim_end_matches('/').to_owned()),
        })
    }

    pub(crate) fn endpoint(&self) -> &str {
        if let Some(server) = &self.server {
            return server;
        }
        match self.provider {
            KeyProvider::OpenRouter => "https://openrouter.ai/api/v1",
            KeyProvider::OpenAi => "https://api.openai.com/v1",
        }
    }

    /// A client for `model`, which asks it for no reasoning.
    pub(crate) fn model(&self, model: &str) -> OpenRouter {
        self.client(model, "none")
    }

    /// A client for `model` that asks for the reasoning effort given; empty sends none.
    pub(crate) fn client(&self, model: &str, reasoning: &str) -> OpenRouter {
        self.client_with(model, reasoning, Box::new(UreqTransport::default()))
    }

    /// The same client over `transport`.
    pub(crate) fn client_with(
        &self,
        model: &str,
        reasoning: &str,
        transport: Box<dyn Transport + Send + Sync>,
    ) -> OpenRouter {
        let client = OpenRouter::new(
            self.key.as_str(),
            model,
            self.endpoint(),
            reasoning,
            transport,
        );
        match self.provider {
            KeyProvider::OpenRouter => client,
            KeyProvider::OpenAi => client.for_openai(),
        }
    }

    pub(crate) fn bearer(&self) -> Zeroizing<String> {
        Zeroizing::new(format!("Bearer {}", self.key.as_str()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_environment_comes_first_and_openrouter_before_openai() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join(".env");
        let none = |_: &str| None;
        assert!(ProviderConfig::choose(&model_key::kept(&file), none).is_none());
        model_key::keep(Some("sk-file-openai"), KeyProvider::OpenAi, &file).unwrap();
        let kept = model_key::kept(&file);
        let found = ProviderConfig::choose(&kept, none).unwrap();
        assert_eq!(found.provider, KeyProvider::OpenAi);
        assert_eq!(found.bearer().as_str(), "Bearer sk-file-openai");
        let found = ProviderConfig::choose(&kept, |name| {
            (name == "OPENROUTER_API_KEY").then(|| " sk-env ".to_owned())
        })
        .unwrap();
        assert_eq!(found.provider, KeyProvider::OpenRouter);
        assert_eq!(found.bearer().as_str(), "Bearer sk-env");
        let found = ProviderConfig::choose(&kept, |_| Some("  ".to_owned())).unwrap();
        assert_eq!(found.bearer().as_str(), "Bearer sk-file-openai");
    }

    #[test]
    fn a_local_server_takes_every_call() {
        let local = ProviderConfig::local(" http://localhost:11434/v1/ ").unwrap();
        assert_eq!(local.endpoint(), "http://localhost:11434/v1");
        assert_eq!(local.provider, KeyProvider::OpenAi);
        assert!(ProviderConfig::local("localhost:11434").is_err());
        assert!(ProviderConfig::local("file:///tmp/model").is_err());
    }
}
