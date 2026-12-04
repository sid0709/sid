use browser_core::{AgentViewMode, AnswerDepth};

use super::{PageSnapshot, controls::*, model_picker};

pub(super) fn agent(snap: &PageSnapshot) -> String {
    let runs = card(
        &[
            row_link(
                "Run history",
                "See finished runs for this profile.",
                "sid://settings/diary",
            ),
            row(
                "Show the agent panel",
                if cfg!(target_os = "macos") {
                    "Beside the page in this window (⌘K)."
                } else {
                    "Beside the page in this window (Ctrl+K)."
                },
                &switch("agent", "agent", "Show the agent panel", snap.agent_open),
            ),
        ]
        .concat(),
    );
    super::credentials::page(snap) + &models(snap) + &runs
}

fn models(snap: &PageSnapshot) -> String {
    let preferences = &snap.preferences;
    let agent = &preferences.agent;
    let catalog = !snap.guest
        && snap.agent_credentials.provider == crate::sidebar::settings::Provider::OpenRouter;
    let mode = AgentViewMode::OPTIONS.map(|(_, key, label)| (key, label));
    let depth = AnswerDepth::OPTIONS.map(|(_, key, label)| (key, label));
    let mut rows = [
        model(catalog,
            "Model that drives the page",
            "The model that works with pages. The checks between its steps use the decision model.",
            "agent-model",
            &preferences.agent_model,
            "Provider default",
        ),
        model(catalog,
            "Model that plans",
            "Writes the plan before each run, including its starting page, milestones and when it is done. A fast model keeps runs moving.",
            "agent-planner",
            &agent.planner,
            "The driving model",
        ),
        model(catalog,
            "Quick answers",
            "Answers that need no page, such as a conversation or a quick look at your mail or calendar.",
            "agent-quick",
            &agent.quick_model,
            "As before",
        ),
        model(catalog,
            "Deep answers",
            "Answers that need careful thought or several steps of reasoning.",
            "agent-deep",
            &agent.deep_model,
            "As before",
        ),
    ]
    .concat();
    if snap.agent_credentials.provider == crate::sidebar::settings::Provider::OpenRouter {
        rows.push_str(&model(catalog,"Pictures", "Draw a picture in chat and save it in Downloads. Choose a model that can output images.", "agent-image", &agent.image_model, "None"));
    }
    rows.push_str(&model(
        catalog,
        "Summaries",
        "Summarizes a long run’s history when it is folded.",
        "agent-summarizer",
        &agent.summarizer,
        "The driving model",
    ));
    rows.push_str(&model(
        false,
        "Checks",
        "Use a Decisions API model to route requests and check the page between actions.",
        "agent-check",
        &agent.check_model,
        "Automatic routing",
    ));
    if snap.agent_credentials.provider == crate::sidebar::settings::Provider::OpenRouter {
        rows.push_str(&model(
            false,
            "Web search",
            "Find sources for public questions through OpenRouter.",
            "agent-search",
            &agent.search_model,
            "Off",
        ));
    }
    card(&rows)
        + &group(
            "Agent panel defaults",
            "",
            &[
                row(
                    "How it sees the page",
                    "Use the page map, pictures, or both.",
                    &popup(
                        "agent-view-mode",
                        "agent",
                        "How it sees the page",
                        &mode,
                        selected(agent.view_mode, AgentViewMode::OPTIONS),
                    ),
                ),
                row(
                    "What it decides for you",
                    "Choose whether Sid asks before actions such as sending or posting.",
                    &segment(
                        "agent-autonomy",
                        "agent",
                        "What it decides for you",
                        &[("off", "Ask me"), ("on", "Decide")],
                        on(agent.decide_actions),
                        false,
                    ),
                ),
                row(
                    "Answers in words",
                    "Use automatic routing or choose an answer depth.",
                    &segment(
                        "agent-depth",
                        "agent",
                        "Answers in words",
                        &depth,
                        selected(agent.answer_depth, AnswerDepth::OPTIONS),
                        false,
                    ),
                ),
            ]
            .concat(),
        )
}

fn selected<T: PartialEq>(value: T, options: [(T, &'static str, &'static str); 3]) -> &'static str {
    options
        .into_iter()
        .find(|(variant, _, _)| *variant == value)
        .map_or("", |(_, key, _)| key)
}

fn model(
    catalog: bool,
    label: &str,
    detail: &str,
    key: &str,
    value: &str,
    placeholder: &str,
) -> String {
    let control = if catalog {
        model_picker::trigger(key, label, value, placeholder)
    } else {
        form(
            key,
            "agent",
            &input("value", label, value, placeholder),
            "Save",
        )
    };
    row(label, detail, &control)
}
