use super::{PageSnapshot, controls::*};

pub(super) fn agent(snap: &PageSnapshot) -> String {
    let preferences = &snap.preferences;
    let configuration = super::credentials::page(snap);
    let models = card(
        &[
            model(
                "Model that drives the page",
                "agent-model",
                &preferences.agent_model,
                "Provider default",
            ),
            model(
                "Model that plans",
                "agent-planner",
                &preferences.agent.planner,
                "Use the driving model",
            ),
            model(
                "Summaries",
                "agent-summarizer",
                &preferences.agent.summarizer,
                "Use the driving model",
            ),
        ]
        .concat(),
    );
    let runs = card(
        &[
            row_link(
                "Run history",
                "See finished runs for this profile.",
                "sid://settings/diary",
            ),
            row(
                "Show the agent panel",
                "",
                &switch("agent", "agent", "Show the agent panel", snap.agent_open),
            ),
        ]
        .concat(),
    );
    [configuration, models, runs].concat()
}

fn model(label: &str, key: &str, value: &str, placeholder: &str) -> String {
    row(
        label,
        "",
        &form(
            key,
            "agent",
            &input("value", label, value, placeholder),
            "Save",
        ),
    )
}
