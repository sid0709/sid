use super::{PageSnapshot, controls::*, esc};

pub(super) fn agent(snap: &PageSnapshot) -> String {
    let preferences = &snap.preferences;
    let configuration = card(&row(
        "Provider and API key",
        "Configure the provider and key in agent.toml.",
        &submit("agent-config", "open", "agent", "Show configuration"),
    ));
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

pub(super) fn plugins(snap: &PageSnapshot) -> String {
    let skills: String = sid_harness::skill::built_in_names()
        .filter_map(|key| sid_harness::skill::built_in(key).map(|skill| (key, skill)))
        .map(|(key, skill)| {
            let label = sid_harness::skill::title(key);
            let selected = snap.preferences.agent.skills.contains(key);
            let button = format!(
                r#"<form class="inline-form" method="post" action="{}"><!--sid-form-token-->{}<button class="switch" role="switch" type="submit" name="value" value="{}" aria-label="{}" aria-checked="{selected}"></button></form>"#,
                action("agent-skill", "plugins"), hidden("skill", key), on(!selected), esc(&label),
            );
            row(&label, &skill.description, &button)
        }).collect();
    let custom: String = snap
        .preferences
        .agent
        .custom_skills
        .iter()
        .filter_map(|(key, body)| {
            sid_harness::skill::Skill::parse(body)
                .ok()
                .map(|skill| (key, skill))
        })
        .map(|(key, skill)| {
            let enabled = snap.preferences.agent.skills.contains(key);
            let fields = hidden("skill", key) + &hidden("value", on(!enabled));
            let toggle = form(
                "agent-skill",
                "plugins",
                &fields,
                if enabled { "Disable" } else { "Enable" },
            );
            let remove = confirm(
                "remove-custom-skill",
                key,
                "plugins",
                "Remove",
                "Remove this imported skill?",
            );
            row(
                key,
                &skill.description,
                &format!(r#"<div class="form-controls">{toggle}{remove}</div>"#),
            )
        })
        .collect();
    let import = if snap.guest {
        String::new()
    } else {
        row(
            "Import a skill",
            "Choose a SKILL.md file. Enable it to use its instructions in future runs.",
            &submit("agent-import", "skill", "plugins", "Import…"),
        )
    };
    group(
        "Skills",
        "Available to the agent on the next run.",
        &(import + &skills + &custom),
    ) + &card(&row_link(
        "Extensions",
        "See the Chromium extensions in this profile.",
        "sid://extensions",
    ))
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
