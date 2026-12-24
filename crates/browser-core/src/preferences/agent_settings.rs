//! The agent's settings that are the whole app's: a model chosen in any window is every window's
//! next run. What is the person's own stays with their profile (`AgentPreferences`).

use std::{io, path::Path};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{AgentViewMode, AnswerDepth};
use crate::session::{load_json, save_json};

/// The model that drives the page when none is chosen: OpenRouter's name for the newest of DeepSeek's quick ones.
pub const DEFAULT_AGENT_MODEL: &str = "~deepseek/deepseek-flash-latest";

/// The model in its place on a key of OpenAI's, which runs OpenAI's models alone.
pub const OPENAI_AGENT_MODEL: &str = "openai/gpt-6-luna";

/// The model that reads a CAPTCHA check when the agent solves one in Auto mode and none was chosen.
pub const DEFAULT_CAPTCHA_MODEL: &str = "google/gemini-4-neon";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentSettings {
    /// The model that drives the page, as OpenRouter names it.
    pub driving: String,
    /// Handles a human check (reads its picture and acts on it) when the agent solves one in Auto
    /// mode. Blank, `DEFAULT_CAPTCHA_MODEL`.
    pub captcha: String,
    /// Writes the plan before each run, the chat's answers and the plan of a web search.
    /// Blank, the driving model does it.
    pub planning: String,
    /// Answers in words that need no page: a quick one, and one that needs careful thought.
    pub quick: String,
    pub deep: String,
    pub depth: AnswerDepth,
    /// The decision model that checks the screen and routes each request. Blank, the
    /// provider's own.
    pub decider: String,
    /// Searches the web for a fact, through OpenRouter. Blank, Perplexity's Sonar.
    pub search: String,
    /// Summarizes a long run's history. Blank, the driving model.
    pub summary: String,
    /// Draws a picture the person asks for. Blank, no picture is drawn.
    pub image: String,
    /// How the model sees the page.
    pub view: AgentViewMode,
    /// Whether the agent makes every decision instead of asking first.
    pub decides: bool,
    /// The agent only reads: it may open, search and scroll pages, never click, type, fill or
    /// send. It wins over `decides`.
    pub read_only: bool,
    /// The agent checks in with the person before each important step, and asks each time
    /// before what commits beyond the page (step by step). `read_only` and `decides` win over it.
    pub steps: bool,
    /// An OpenAI-compatible model server, such as Ollama's `http://localhost:11434/v1`. Set,
    /// every model call goes there, with the models these settings name, instead of to
    /// OpenRouter or OpenAI.
    pub local_server: String,
    /// A plan the person already pays for, run through its own program on this computer: `claude`
    /// (Claude Code) or `chatgpt` (Codex). Set, the models run on that plan instead of on a
    /// key; a model server of their own still comes first. Blank, a key is used.
    pub subscription: String,
    /// How much the driving model thinks before it answers, when the agent runs on a plan: one of the efforts
    /// the plan's program takes (`low`, `medium`, `high`, ...). Blank, the least. A key's model goes by `thinking`.
    pub effort: String,
    /// Whether the driving model thinks before each step when the agent runs on a key. Off unless the person turns it on:
    /// it thinks for longer than it takes to answer, at every step.
    pub thinking: bool,
    /// The agent panel's header shows the money left on the OpenRouter key, in place of what was
    /// spent today.
    pub show_balance: bool,
}

impl Default for AgentSettings {
    fn default() -> Self {
        Self {
            driving: DEFAULT_AGENT_MODEL.into(),
            captcha: DEFAULT_CAPTCHA_MODEL.into(),
            planning: String::new(),
            quick: String::new(),
            deep: String::new(),
            depth: AnswerDepth::default(),
            decider: String::new(),
            search: String::new(),
            summary: String::new(),
            image: String::new(),
            view: AgentViewMode::default(),
            decides: false,
            read_only: false,
            steps: false,
            local_server: String::new(),
            subscription: String::new(),
            effort: String::new(),
            thinking: false,
            show_balance: true,
        }
    }
}

impl AgentSettings {
    pub fn load(path: &Path) -> io::Result<Option<Self>> {
        load_json(path)
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        save_json(self, path)
    }

    /// The agent's permission, in words: read only, step by step, ask first or auto.
    pub fn permission(&self) -> &'static str {
        if self.read_only {
            "Read only"
        } else if self.decides {
            "Auto"
        } else if self.steps {
            "Step by step"
        } else {
            "Ask first"
        }
    }

    /// The driving model, or the default when it was left blank.
    pub fn driving_model(&self) -> &str {
        model_id(&self.driving).unwrap_or(DEFAULT_AGENT_MODEL)
    }

    /// The model that handles a human check in Auto mode, or the default when it was left blank.
    pub fn captcha_model(&self) -> &str {
        model_id(&self.captcha).unwrap_or(DEFAULT_CAPTCHA_MODEL)
    }

    /// What a profile file of an earlier Sid kept of these, for the launch that first keeps
    /// them for the whole app. The driving model is blank when the profile chose none.
    pub fn from_earlier_profile(path: &Path) -> io::Result<Option<Self>> {
        let Some(profile) = load_json::<Value>(path)? else {
            return Ok(None);
        };
        let preferences = &profile["preferences"];
        let agent = &preferences["agent"];
        let text = |value: &Value| value.as_str().unwrap_or_default().trim().to_owned();
        Ok(Some(Self {
            driving: text(&preferences["agent_model"]),
            captcha: DEFAULT_CAPTCHA_MODEL.into(),
            planning: text(&agent["planner"]),
            quick: text(&agent["quick_model"]),
            deep: text(&agent["deep_model"]),
            depth: AnswerDepth::deserialize(&agent["answer_depth"]).unwrap_or_default(),
            decider: text(&agent["check_model"]),
            search: text(&agent["search_model"]),
            summary: text(&agent["summarizer"]),
            image: text(&agent["image_model"]),
            view: AgentViewMode::deserialize(&agent["view_mode"]).unwrap_or_default(),
            decides: agent["decide_actions"].as_bool().unwrap_or(false),
            read_only: false,
            steps: false,
            local_server: String::new(),
            subscription: String::new(),
            effort: String::new(),
            thinking: false,
            show_balance: true,
        }))
    }
}

/// A model id as chosen or typed, or nothing when it was left blank.
pub fn model_id(value: &str) -> Option<&str> {
    let value = value.trim();
    (!value.is_empty()).then_some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_settings_have_the_defaults_and_choices_survive_a_save() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("agent.json");
        assert_eq!(AgentSettings::load(&path).unwrap(), None);
        let mut settings: AgentSettings = serde_json::from_str(r#"{"quick":"a/b"}"#).unwrap();
        assert_eq!(settings.driving_model(), DEFAULT_AGENT_MODEL);
        assert_eq!(settings.captcha_model(), DEFAULT_CAPTCHA_MODEL);
        assert_eq!(settings.view, AgentViewMode::Hybrid);
        assert_eq!(settings.depth, AnswerDepth::Auto);
        settings.driving = "  ".into();
        assert_eq!(settings.driving_model(), DEFAULT_AGENT_MODEL);
        settings.captcha = "  ".into();
        assert_eq!(settings.captcha_model(), DEFAULT_CAPTCHA_MODEL);
        settings.depth = AnswerDepth::Deep;
        settings.decides = true;
        settings.subscription = "claude".into();
        assert!(
            !settings.thinking,
            "the driving model answers at once until the person turns its thinking on"
        );
        settings.thinking = true;
        settings.save(&path).unwrap();
        assert_eq!(AgentSettings::load(&path).unwrap(), Some(settings.clone()));
        // Step by step is kept too, and said as the permission when nothing wins over it.
        assert_eq!(settings.permission(), "Auto");
        settings.decides = false;
        settings.steps = true;
        assert_eq!(settings.permission(), "Step by step");
        settings.save(&path).unwrap();
        assert_eq!(AgentSettings::load(&path).unwrap(), Some(settings));
        // Settings kept before plans could be used have none.
        assert_eq!(
            serde_json::from_str::<AgentSettings>(r#"{"decides":true}"#)
                .unwrap()
                .subscription,
            ""
        );
        assert_eq!(model_id("  openai/x "), Some("openai/x"));
        assert_eq!(model_id(" "), None);
    }

    #[test]
    fn an_earlier_profile_hands_over_its_choices() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("browser.json");
        assert_eq!(AgentSettings::from_earlier_profile(&path).unwrap(), None);
        std::fs::write(
            &path,
            r#"{"preferences":{"agent_model":"anthropic/claude","agent":{
                "planner":"p/p","quick_model":"q/q","deep_model":"d/d","image_model":"i/i",
                "check_model":"c/c","search_model":"s/s","summarizer":"m/m",
                "answer_depth":"quick","view_mode":"image","decide_actions":true}}}"#,
        )
        .unwrap();
        let earlier = AgentSettings::from_earlier_profile(&path).unwrap().unwrap();
        assert_eq!(
            earlier,
            AgentSettings {
                driving: "anthropic/claude".into(),
                captcha: DEFAULT_CAPTCHA_MODEL.into(),
                planning: "p/p".into(),
                quick: "q/q".into(),
                deep: "d/d".into(),
                depth: AnswerDepth::Quick,
                decider: "c/c".into(),
                search: "s/s".into(),
                summary: "m/m".into(),
                image: "i/i".into(),
                view: AgentViewMode::Image,
                decides: true,
                read_only: false,
                steps: false,
                local_server: String::new(),
                subscription: String::new(),
                effort: String::new(),
                thinking: false,
                show_balance: true,
            }
        );
        assert_eq!(earlier.permission(), "Auto");
        let reading = AgentSettings {
            read_only: true,
            ..earlier
        };
        assert_eq!(
            reading.permission(),
            "Read only",
            "Read only wins over Auto"
        );
        assert_eq!(AgentSettings::default().permission(), "Ask first");
        std::fs::write(&path, "{}").unwrap();
        let empty = AgentSettings::from_earlier_profile(&path).unwrap().unwrap();
        assert_eq!(empty.driving, "");
        assert_eq!(empty.view, AgentViewMode::Hybrid);
    }
}
