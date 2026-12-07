//! The top of You and the Agent: one switch that turns every AI feature of the profile off,
//! and what each feature is set to now.

use super::{PageSnapshot, controls::*};

pub(super) fn ai_features(snap: &PageSnapshot) -> String {
    if snap.guest {
        return String::new();
    }
    let on = !snap.preferences.ai_off;
    let switch_row = row(
        "Use AI features",
        if on {
            "The agent panel, the Full Agent, Lasso, Group Tabs with AI and Ask in the address bar. Off, none of them shows and no model is called."
        } else {
            "Off: the agent panel, the Full Agent, Lasso, Group Tabs with AI and Ask in the address bar are hidden, and no model is called."
        },
        &switch("ai-features", "agent", "Use AI features", on),
    );
    let state = |enabled: bool| if on && enabled { "On" } else { "Off" };
    let lasso = &snap.preferences.lasso;
    let permission = snap
        .agent
        .as_ref()
        .map_or("Ask first", |view| view.settings.permission());
    let key = snap.agent.as_ref().map_or("Not set", |view| {
        if view.in_use.is_some() {
            "Set"
        } else {
            "Not set"
        }
    });
    let status = [
        ("Agent panel and Full Agent", state(true)),
        ("Lasso on selected text", state(lasso.selection)),
        ("Lasso on an area of the page", state(lasso.area)),
        ("Group Tabs with AI", state(true)),
        ("Ask in the address bar", state(true)),
        (
            "What the agent may do",
            if on { permission } else { "Nothing" },
        ),
        ("Provider key", key),
    ]
    .into_iter()
    .map(|(name, value)| {
        // "Set" here says a key is kept; on the shortcut button it is the verb.
        let value = if value == "Set" {
            Text::Data(crate::locale::t_in("status", value).into())
        } else {
            Text::Words(value)
        };
        row(
            name,
            "",
            &format!(r#"<span class="detail">{}</span>"#, value.html()),
        )
    })
    .collect::<String>();
    group(
        "AI features",
        "The agent's permission is chosen in the agent panel: Read only, Ask first or Auto. Payments and deletions are asked about every time in Ask first.",
        &(switch_row + &status),
    )
}
