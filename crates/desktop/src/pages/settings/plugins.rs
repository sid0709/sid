use sid_harness::skill::{self, Skill};

use super::{PageSnapshot, controls::*, esc};

pub(super) fn page(snap: &PageSnapshot) -> String {
    format!(
        r#"<div class="plugin-tabs"><div class="segment" role="tablist" aria-label="Plugins &amp; MCPs">
<button type="button" role="tab" aria-controls="plugin-skills" data-plugin-tab="skills" aria-selected="true">Skills</button>
<button type="button" role="tab" aria-controls="plugin-mcps" data-plugin-tab="mcps" aria-selected="false">MCPs</button>
</div></div><div id="plugin-skills" class="section" role="tabpanel" aria-label="Skills">{}</div><div id="plugin-mcps" class="section" role="tabpanel" aria-label="MCPs" hidden>{}</div>"#,
        skills(snap),
        super::connections::mcp(snap)
    )
}

fn skills(snap: &PageSnapshot) -> String {
    let mut built_in: Vec<_> = skill::built_in_names()
        .filter_map(|key| skill::built_in(key).map(|item| (skill::title(key), key, item)))
        .collect();
    built_in.sort_unstable_by(|left, right| left.0.cmp(&right.0));
    let built_in_count = built_in.len();
    let bundled: String = built_in
        .into_iter()
        .map(|(label, key, item)| skill_row(snap, &label, key, &item, false))
        .collect();
    let imported: String = snap
        .preferences
        .agent
        .custom_skills
        .iter()
        .filter_map(|(key, body)| Skill::parse(body).ok().map(|item| (key, item)))
        .map(|(key, item)| skill_row(snap, key, key, &item, true))
        .collect();
    let bundled = group(&format!("Built-in ({built_in_count})"), "", &bundled);
    let imported = if imported.is_empty() {
        String::new()
    } else {
        group("Imported", "", &imported)
    };
    let button = if snap.guest {
        String::new()
    } else {
        submit("agent-import", "skill", "plugins", "Import")
    };
    card(&row(
        "Skills",
        "Short instructions Sid can use on a run. Enable the ones you want it to consider.",
        &button,
    )) + &bundled
        + &imported
}

fn skill_row(snap: &PageSnapshot, label: &str, key: &str, item: &Skill, custom: bool) -> String {
    let selected = snap.preferences.agent.skills.contains(key);
    let actions = format!(
        r#"<form class="inline-form" method="post" action="{}"><!--sid-form-token-->{}<button class="switch" role="switch" type="submit" name="value" value="{}" aria-label="{}" aria-checked="{selected}"></button></form>"#,
        action("agent-skill", "plugins"),
        hidden("skill", key),
        on(!selected),
        esc(label),
    );
    let body = format!(r#"<div class="skill-text">{}</div>"#, esc(&item.body));
    let read = sheet("Read", label, &item.description, &body, None);
    let remove = if custom {
        confirm(
            "remove-custom-skill",
            key,
            "plugins",
            "Remove",
            "Remove this imported skill?",
        )
    } else {
        String::new()
    };
    let glyph = match key {
        "browser-tabs" => "square",
        "gmail" => "mail",
        "google-search" => "search",
        "google-accounts" => "person",
        "messages" => "chat",
        _ => "document",
    };
    format!(
        r#"<div class="row"><span class="skill-icon">{}</span>{}<div class="form-controls">{read}{actions}{remove}</div></div>"#,
        icon(glyph, 16),
        description(label, &item.description)
    )
}
