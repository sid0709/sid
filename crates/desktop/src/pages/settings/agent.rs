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

pub(super) fn memory(snap: &PageSnapshot) -> String {
    if snap.guest {
        return card(&row(
            "Guest session",
            "Saved agent notes belong to regular profiles.",
            "",
        ));
    }
    let notes: String = snap
        .preferences
        .agent
        .notes
        .iter()
        .map(|note| {
            row(
                &note.title,
                &note.text,
                &confirm(
                    "agent-note-remove",
                    &note.title,
                    "memory",
                    "Delete",
                    "Delete this note?",
                ),
            )
        })
        .collect();
    let fields = input("title", "Note title", "", "Title")
        + r#"<textarea class="field" name="value" rows="3" maxlength="700" aria-label="Note text" placeholder="A preference or detail for Sid"></textarea>"#;
    let add = row(
        "Add or update a note",
        "Use the same title to update an existing note.",
        &form("agent-note", "memory", &fields, "Save"),
    );
    group(
        "Memory Vault",
        "Notes are shared with your configured model when you start a run.",
        &(notes + &add),
    )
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
    group("Skills", "Available to the agent on the next run.", &skills)
        + &card(&row_link(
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
