//! The provider a run calls: its key and the clients of its models.

use std::{env, path::Path, time::Duration};

use browser_core::{DEFAULT_AGENT_MODEL, OPENAI_AGENT_MODEL};
use sid_harness::{
    openrouter::{OpenRouter, Transport, UreqTransport},
    ports::{Error, Model, ModelRequest, ModelResponse},
};
use zeroize::Zeroizing;

use super::{
    model_key::{self, Kept, KeyProvider},
    subscription::{CALL_LIMIT, CliModel, Subscription},
};

/// A model of the run's provider, whichever that is: a key's, a model server's or a plan's.
pub(crate) struct Engine(Box<dyn Model + Send + Sync>);

impl Model for Engine {
    fn complete(&self, request: ModelRequest) -> Result<ModelResponse, Error> {
        self.0.complete(request)
    }

    fn complete_streaming(
        &self,
        request: ModelRequest,
        on_text: &mut dyn FnMut(&str),
    ) -> Result<ModelResponse, Error> {
        self.0.complete_streaming(request, on_text)
    }

    fn name(&self) -> &str {
        self.0.name()
    }
}

#[derive(Clone)]
pub(crate) struct ProviderConfig {
    /// The provider whose key the calls carry. A plan carries none, and says OpenAI here, which
    /// nothing reads while `subscription` is set.
    pub provider: KeyProvider,
    key: Zeroizing<String>,
    /// A model server of the person's own, which takes every call.
    server: Option<String>,
    /// A plan of the person's, run through its own program in place of a key.
    subscription: Option<Subscription>,
    /// The key the person keeps beside the plan. The plan's program runs the models that drive and answer; this key serves
    /// what a key's provider is made for: the decision model that checks the screen, which answers in a second and is asked
    /// at every step, where a program that starts for each call takes seconds and spends the plan's allowance.
    keyed: Option<Box<ProviderConfig>>,
}

impl ProviderConfig {
    /// A key in the environment first, else in Sid's `.env`; OpenRouter's when there is one.
    pub(crate) fn find(env_file: &Path) -> Result<Self, String> {
        let kept = model_key::kept(env_file);
        Self::choose(&kept, |name| env::var(name).ok()).ok_or_else(|| {
            format!(
                "No model key found. Put OPENROUTER_API_KEY=... (or, without it, \
                 OPENAI_API_KEY=...) in {} (the app reads that file), or choose your Claude \
                 or ChatGPT plan in Settings.",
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
                subscription: None,
                keyed: None,
            })
        })
    }

    /// The agent run on a Claude or ChatGPT plan, through the person's own program of it.
    pub(crate) fn plan(subscription: Subscription) -> Self {
        Self {
            provider: KeyProvider::OpenAi,
            key: Zeroizing::new(String::new()),
            server: None,
            subscription: Some(subscription),
            keyed: None,
        }
    }

    /// The same, with the key the person keeps beside the plan, when there is one.
    pub(crate) fn with_key(mut self, keyed: Option<ProviderConfig>) -> Self {
        self.keyed = keyed
            .filter(|keyed| keyed.subscription.is_none() && keyed.server.is_none())
            .map(Box::new);
        self
    }

    /// The key kept beside the plan, for what only a key serves.
    pub(crate) fn keyed(&self) -> Option<&ProviderConfig> {
        self.keyed.as_deref()
    }

    /// The plan the calls run on, when they run on one and not on a key.
    pub(crate) fn subscription(&self) -> Option<Subscription> {
        self.subscription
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
            subscription: None,
            keyed: None,
        })
    }

    /// Whether the calls go to a model server of the person's own.
    pub(crate) fn own_server(&self) -> bool {
        self.subscription.is_none() && self.server.is_some()
    }

    pub(crate) fn endpoint(&self) -> &str {
        if self.subscription.is_some() {
            return "";
        }
        if let Some(server) = &self.server {
            return server;
        }
        match self.provider {
            KeyProvider::OpenRouter => "https://openrouter.ai/api/v1",
            KeyProvider::OpenAi => "https://api.openai.com/v1",
        }
    }

    /// A model for `model`, which asks it for no reasoning: on the key, the server or the plan the
    /// person set.
    pub(crate) fn model(&self, model: &str) -> Engine {
        self.engine(model, "none", None)
    }

    /// A model for `model` that asks for the reasoning effort given (empty sends none) and gives
    /// a call up after `timeout`, or after the usual time when there is none.
    pub(crate) fn engine(&self, model: &str, reasoning: &str, timeout: Option<Duration>) -> Engine {
        if let Some(plan) = self.subscription {
            return Engine(Box::new(CliModel::new(
                plan,
                model,
                reasoning,
                timeout.unwrap_or(CALL_LIMIT),
            )));
        }
        let transport: Box<dyn Transport + Send + Sync> = match timeout {
            Some(limit) => Box::new(UreqTransport::with_timeout(limit)),
            None => Box::new(UreqTransport::default()),
        };
        Engine(Box::new(self.client_with(model, reasoning, transport)))
    }

    /// A client for `model` that asks for the reasoning effort given; empty sends none. It speaks
    /// to a key's provider, or to the model server: a plan has none, and uses `engine`.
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
            self.served(model),
            self.endpoint(),
            reasoning,
            transport,
        );
        match self.provider {
            KeyProvider::OpenRouter => client,
            KeyProvider::OpenAi => client.for_openai(),
        }
    }

    /// The model a call asks for. A key of OpenAI's runs OpenAI's models alone, and Sid's default is of another company:
    /// on that key the one Sid has for OpenAI takes its place. Any other model is asked for by its name.
    fn served<'a>(&self, model: &'a str) -> &'a str {
        let openai = self.provider == KeyProvider::OpenAi && self.server.is_none();
        if openai && model == DEFAULT_AGENT_MODEL { OPENAI_AGENT_MODEL } else { model }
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
    fn a_plan_keeps_the_key_beside_it_for_what_a_key_serves() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join(".env");
        model_key::keep(Some("sk-or-kept"), KeyProvider::OpenRouter, &file).unwrap();
        let kept = model_key::kept(&file);
        let key = ProviderConfig::choose(&kept, |_| None);
        let plan = ProviderConfig::plan(Subscription::Claude).with_key(key);
        // The plan runs the models, and the key is there beside it.
        assert_eq!(plan.subscription(), Some(Subscription::Claude));
        assert_eq!(
            plan.keyed().map(|keyed| keyed.provider),
            Some(KeyProvider::OpenRouter)
        );
        assert_eq!(
            plan.keyed().map(|keyed| keyed.bearer().to_string()),
            Some("Bearer sk-or-kept".to_owned())
        );
        // No key kept, none beside the plan; a plan or a server is never taken for one.
        assert!(ProviderConfig::plan(Subscription::Claude).keyed().is_none());
        let not_a_key = ProviderConfig::plan(Subscription::ChatGpt);
        assert!(
            ProviderConfig::plan(Subscription::Claude)
                .with_key(Some(not_a_key))
                .keyed()
                .is_none()
        );
        let server = ProviderConfig::local("http://localhost:11434/v1").unwrap();
        assert!(
            ProviderConfig::plan(Subscription::Claude)
                .with_key(Some(server))
                .keyed()
                .is_none()
        );
    }

    #[test]
    fn a_key_of_openais_runs_openais_model_in_place_of_the_default() {
        let key = |provider, name: &str| {
            let temp = tempfile::tempdir().unwrap();
            let file = temp.path().join(".env");
            model_key::keep(Some("sk-kept"), provider, &file).unwrap();
            let config = ProviderConfig::choose(&model_key::kept(&file), |_| None).unwrap();
            config.model(name).name().to_owned()
        };
        assert_eq!(key(KeyProvider::OpenAi, DEFAULT_AGENT_MODEL), OPENAI_AGENT_MODEL);
        // What the person chose is asked for as it is, also when that key cannot run it: they are told so.
        assert_eq!(key(KeyProvider::OpenAi, "openai/gpt-x"), "openai/gpt-x");
        assert_eq!(key(KeyProvider::OpenAi, "another/model"), "another/model");
        assert_eq!(key(KeyProvider::OpenRouter, DEFAULT_AGENT_MODEL), DEFAULT_AGENT_MODEL);
        // A server of the person's own names its models as it likes.
        let local = ProviderConfig::local("http://localhost:11434/v1").unwrap();
        assert_eq!(local.model(DEFAULT_AGENT_MODEL).name(), DEFAULT_AGENT_MODEL);
    }

    #[test]
    fn a_local_server_takes_every_call() {
        let local = ProviderConfig::local(" http://localhost:11434/v1/ ").unwrap();
        assert_eq!(local.endpoint(), "http://localhost:11434/v1");
        assert_eq!(local.provider, KeyProvider::OpenAi);
        assert!(ProviderConfig::local("localhost:11434").is_err());
        assert!(ProviderConfig::local("file:///tmp/model").is_err());
    }

    #[test]
    fn a_plan_carries_no_key_and_runs_the_models_of_its_own_company() {
        let plan = ProviderConfig::plan(Subscription::Claude);
        assert_eq!(plan.subscription(), Some(Subscription::Claude));
        assert_eq!(plan.endpoint(), "");
        assert_eq!(
            plan.model("anthropic/claude-sonnet-5.5").name(),
            "claude-sonnet-5-5"
        );
        // A model of another company is answered by the plan's own standard one.
        assert_eq!(plan.model("openai/gpt-6-luna").name(), "sonnet");
        let local = ProviderConfig::local("http://localhost:11434/v1").unwrap();
        assert_eq!(local.subscription(), None);
        assert_eq!(local.model("llama3.2").name(), "llama3.2");
    }
}
