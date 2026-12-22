//! A Claude or ChatGPT plan, used through the person's own command line program: Claude Code
//! (`claude`) or Codex (`codex`), signed in by the person. Sid starts the program for each model
//! call and reads what it answers, so the sign-in, the token and the plan stay with the program.
//! Sid never sees or keeps them, and nothing goes through a server of Sid's.

mod claude;
mod codex;
mod decide;
mod find;
mod model;
mod process;
mod prompt;
mod status;

use browser_core::OPENAI_AGENT_MODEL;

use crate::locale::{phrase, t};

pub(crate) use decide::CliDecider;
pub(crate) use model::{CALL_LIMIT, CliModel};
pub(crate) use process::stop_calls_with;
pub(crate) use status::{Login, Status, probe};

/// A plan the agent can run on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Subscription {
    Claude,
    ChatGpt,
}

impl Subscription {
    pub(crate) const ALL: [Self; 2] = [Self::Claude, Self::ChatGpt];

    /// How `agent.json` and the settings page name it.
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::ChatGpt => "chatgpt",
        }
    }

    pub(crate) fn from_key(value: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|subscription| subscription.key() == value.trim())
    }

    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::Claude => "Claude",
            Self::ChatGpt => "ChatGPT",
        }
    }

    /// The program that carries its calls.
    pub(crate) fn program(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::ChatGpt => "codex",
        }
    }

    pub(crate) fn program_title(self) -> &'static str {
        match self {
            Self::Claude => "Claude Code",
            Self::ChatGpt => "Codex",
        }
    }

    /// What the person types in a terminal to sign the program in.
    pub(crate) fn sign_in(self) -> &'static str {
        match self {
            Self::Claude => "claude auth login",
            Self::ChatGpt => "codex login",
        }
    }

    /// The prefix OpenRouter puts before this company's model ids, which the settings use.
    pub(crate) fn vendor(self) -> &'static str {
        match self {
            Self::Claude => "anthropic/",
            Self::ChatGpt => "openai/",
        }
    }

    /// Whether the program of this plan runs `id`, a model id as OpenRouter lists it: a model of this company's. The
    /// picker of the driving model lists these and no others while the agent runs on the plan.
    pub(crate) fn runs(self, id: &str) -> bool {
        id.trim().starts_with(self.vendor())
    }

    /// The thinking efforts the program takes, the least first. The settings keep one of them for the driving model.
    pub(crate) fn efforts(self) -> &'static [&'static str] {
        match self {
            Self::Claude => &["low", "medium", "high", "xhigh", "max"],
            Self::ChatGpt => &["low", "medium", "high"],
        }
    }

    /// `kept`, the effort the settings hold, when this program takes it; else the least, which is the quickest.
    pub(crate) fn effort_or_least(self, kept: &str) -> &'static str {
        let kept = kept.trim();
        self.efforts()
            .iter()
            .copied()
            .find(|effort| *effort == kept)
            .unwrap_or(self.efforts()[0])
    }

    /// What the plan runs when the settings name none of this company's models, for the person to read.
    pub(crate) fn standard_title(self) -> Option<&'static str> {
        match self {
            Self::Claude => Some("Sonnet"),
            Self::ChatGpt => None,
        }
    }

    /// How an effort is written for the person.
    pub(crate) fn effort_title(effort: &str) -> &'static str {
        match effort {
            "medium" => t("Medium"),
            "high" => t("High"),
            "xhigh" => t("Extra high"),
            "max" => t("Max"),
            _ => t("Low"),
        }
    }

    /// What the control of the efforts is called, and what it does.
    pub(crate) fn effort_heading() -> &'static str {
        t("Thinking effort")
    }

    pub(crate) fn effort_help() -> &'static str {
        t("How much the model thinks before each step. More is slower and uses more of your plan.")
    }

    /// What the pickers of a model say while the settings name a model of another company: what runs in its place.
    pub(crate) fn standard_note(self) -> String {
        match self.standard_title() {
            Some(standard) => phrase(
                "Your {} plan runs {} until you pick one of its models above.",
                &[&self.title(), &standard],
            ),
            None => phrase(
                "Your {} plan runs the model {} is set to until you pick one of its models above.",
                &[&self.title(), &self.program_title()],
            ),
        }
    }

    /// What the pickers say in place of a price: a plan has none per token.
    pub(crate) fn price_note(self) -> String {
        phrase(
            "Runs on your {} plan: no price per token.",
            &[&self.title()],
        )
    }

    /// What the program reads from the environment in place of the plan. It is taken away from
    /// the program's calls, so that they run on the plan the person chose.
    fn keys(self) -> &'static [&'static str] {
        match self {
            Self::Claude => &[
                "ANTHROPIC_API_KEY",
                "ANTHROPIC_AUTH_TOKEN",
                "CLAUDE_CODE_USE_BEDROCK",
                "CLAUDE_CODE_USE_VERTEX",
                "CLAUDE_CODE_USE_FOUNDRY",
            ],
            Self::ChatGpt => &["OPENAI_API_KEY", "CODEX_API_KEY"],
        }
    }

    /// What the program is told in its environment so that a call is only the call: Claude Code
    /// then sends nothing beside it (no telemetry, error reports or update checks, its own
    /// `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC`), and ends as soon as it has answered. With it a
    /// step of a run took 4.7 s; without it 6.9 to 7.3 s, the answer the same.
    ///
    /// `FORCE_PROMPT_CACHING_5M` keeps every mark Claude Code puts for the cache at the
    /// provider's five minutes. The history Sid marks (`prompt::Piece::Cached`) has those five
    /// minutes too, and the provider refuses a mark kept an hour that comes after one kept five
    /// minutes. A plan's calls may otherwise be kept an hour, as Claude Code 2.1 decides for them.
    fn quiet(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::Claude => &[
                ("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1"),
                ("FORCE_PROMPT_CACHING_5M", "1"),
            ],
            Self::ChatGpt => &[],
        }
    }

    /// The model that drives and answers when the settings name none of this company's. Claude
    /// Code's own name for a family is used, so that each version of the program takes the
    /// newest model it knows (`sonnet` is `claude-sonnet-5-5` today).
    fn standard(self) -> Option<&'static str> {
        match self {
            Self::Claude => Some("sonnet"),
            Self::ChatGpt => None,
        }
    }

    /// The quick model of the checks and the router, when the settings name none.
    pub(crate) fn quick(self) -> Option<&'static str> {
        match self {
            Self::Claude => Some("haiku"),
            Self::ChatGpt => None,
        }
    }

    /// The name the program takes for a model id of the settings, or none to leave the model to
    /// the program: OpenRouter's `anthropic/claude-sonnet-5.5` is Claude Code's
    /// `claude-sonnet-5-5`, and `openai/gpt-x` is Codex's `gpt-x`. An id of another company
    /// cannot run here, and so is answered by the standard model of this one. Codex's own choice stands before the
    /// one Sid has for OpenAI, which no person chose.
    pub(crate) fn program_model(self, id: &str) -> Option<String> {
        let id = id.trim();
        let id = id.split(':').next().unwrap_or(id);
        if id.is_empty() || (self == Self::ChatGpt && id == OPENAI_AGENT_MODEL) {
            return self.standard().map(str::to_owned);
        }
        let name = match id.strip_prefix(self.vendor()) {
            Some(name) => name,
            None if !id.contains('/') && self.names(id) => id,
            None => return self.standard().map(str::to_owned),
        };
        Some(match self {
            Self::Claude => name.replace('.', "-"),
            Self::ChatGpt => name.to_owned(),
        })
    }

    /// Whether a name without a company in front is one of this company's models.
    fn names(self, name: &str) -> bool {
        match self {
            Self::Claude => {
                name.starts_with("claude") || ["sonnet", "opus", "haiku"].contains(&name)
            }
            Self::ChatGpt => {
                name.starts_with("gpt")
                    || name.starts_with("codex")
                    || name
                        .strip_prefix('o')
                        .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use browser_core::DEFAULT_AGENT_MODEL;

    use super::*;

    #[test]
    fn a_plan_is_named_by_its_key() {
        for subscription in Subscription::ALL {
            assert_eq!(
                Subscription::from_key(subscription.key()),
                Some(subscription)
            );
        }
        assert_eq!(
            Subscription::from_key(" claude "),
            Some(Subscription::Claude)
        );
        assert_eq!(Subscription::from_key(""), None);
        assert_eq!(Subscription::from_key("grok"), None);
    }

    #[test]
    fn a_plan_runs_the_models_of_its_own_company_and_takes_its_own_efforts() {
        assert!(Subscription::Claude.runs("anthropic/claude-sonnet-5.5"));
        assert!(Subscription::Claude.runs(" anthropic/claude-opus-5.5 "));
        assert!(!Subscription::Claude.runs("openai/gpt-6-luna"));
        assert!(!Subscription::Claude.runs("sonnet"));
        assert!(Subscription::ChatGpt.runs("openai/gpt-6-luna"));
        assert_eq!(
            Subscription::Claude.efforts(),
            ["low", "medium", "high", "xhigh", "max"]
        );
        // What the settings hold is used when the program takes it, and the least otherwise.
        assert_eq!(Subscription::Claude.effort_or_least("xhigh"), "xhigh");
        assert_eq!(Subscription::Claude.effort_or_least(" max "), "max");
        assert_eq!(Subscription::Claude.effort_or_least(""), "low");
        assert_eq!(Subscription::Claude.effort_or_least("none"), "low");
        assert_eq!(Subscription::ChatGpt.effort_or_least("xhigh"), "low");
    }

    #[test]
    fn claude_takes_its_own_models_in_its_own_spelling() {
        let claude = Subscription::Claude;
        assert_eq!(
            claude
                .program_model("anthropic/claude-sonnet-5.5")
                .as_deref(),
            Some("claude-sonnet-5-5")
        );
        assert_eq!(
            claude
                .program_model("anthropic/claude-3.7-sonnet:thinking")
                .as_deref(),
            Some("claude-3-7-sonnet")
        );
        assert_eq!(claude.program_model("opus").as_deref(), Some("opus"));
        assert_eq!(
            claude.program_model("claude-opus-5-5").as_deref(),
            Some("claude-opus-5-5")
        );
        // The app's default model is another company's: Claude answers with its standard one instead.
        assert_eq!(
            claude.program_model(DEFAULT_AGENT_MODEL).as_deref(),
            Some("sonnet")
        );
        assert_eq!(
            claude.program_model("google/gemini-x").as_deref(),
            Some("sonnet")
        );
        assert_eq!(claude.program_model("  ").as_deref(), Some("sonnet"));
    }

    #[test]
    fn chatgpt_leaves_the_model_to_codex_unless_an_openai_one_is_chosen() {
        let chatgpt = Subscription::ChatGpt;
        assert_eq!(chatgpt.program_model(DEFAULT_AGENT_MODEL), None);
        assert_eq!(chatgpt.program_model(OPENAI_AGENT_MODEL), None);
        assert_eq!(chatgpt.program_model(""), None);
        assert_eq!(chatgpt.program_model("anthropic/claude-x"), None);
        assert_eq!(
            chatgpt.program_model("openai/gpt-5.1-codex").as_deref(),
            Some("gpt-5.1-codex")
        );
        assert_eq!(chatgpt.program_model("o3").as_deref(), Some("o3"));
        assert_eq!(
            chatgpt.program_model("gpt-6-mini").as_deref(),
            Some("gpt-6-mini")
        );
        assert_eq!(chatgpt.program_model("openai"), None);
    }
}
