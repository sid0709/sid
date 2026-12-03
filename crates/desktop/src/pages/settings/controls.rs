use super::esc;

pub(super) fn icon(name: &str, size: u8) -> String {
    crate::icons::web_icon(name, size)
}

pub(super) fn group(title: &str, detail: &str, rows: &str) -> String {
    let description = if detail.is_empty() {
        String::new()
    } else {
        format!("<p>{}</p>", esc(detail))
    };
    format!(
        r#"<section class="section"><div class="section-head"><h2>{}</h2>{description}</div><div class="card">{rows}</div></section>"#,
        esc(title)
    )
}

pub(super) fn description(title: &str, detail: &str) -> String {
    let detail = if detail.is_empty() {
        String::new()
    } else {
        format!(r#"<span class="detail">{}</span>"#, esc(detail))
    };
    format!("<div><strong>{}</strong>{detail}</div>", esc(title))
}

pub(super) fn row(title: &str, detail: &str, control: &str) -> String {
    format!(
        r#"<div class="row">{}{control}</div>"#,
        description(title, detail)
    )
}

pub(super) fn row_link(title: &str, detail: &str, href: &str) -> String {
    format!(
        r#"<a class="row row-link" href="{}">{}<span class="link-arrow">{}</span></a>"#,
        esc(href),
        description(title, detail),
        icon("chevron-right", 14)
    )
}

pub(super) fn action(key: &str, back: &str) -> String {
    format!("sid://settings/apply/{key}?back={back}")
}

pub(super) fn on(enabled: bool) -> &'static str {
    if enabled { "on" } else { "off" }
}

pub(super) fn switch(key: &str, back: &str, label: &str, enabled: bool) -> String {
    format!(
        r#"<form class="inline-form" method="post" action="{}"><!--sid-form-token--><button class="switch" role="switch" type="submit" name="value" value="{}" aria-label="{}" aria-checked="{enabled}"></button></form>"#,
        action(key, back),
        on(!enabled),
        esc(label),
    )
}

pub(super) fn submit(key: &str, value: &str, back: &str, label: &str) -> String {
    format!(
        r#"<form class="inline-form" method="post" action="{}"><!--sid-form-token--><button class="button" type="submit" name="value" value="{value}">{}</button></form>"#,
        action(key, back),
        esc(label),
        value = esc(value),
    )
}

pub(super) fn option(value: &str, label: &str, selected: bool) -> String {
    format!(
        r#"<option value="{value}" {}>{}</option>"#,
        if selected { "selected" } else { "" },
        esc(label),
        value = esc(value),
    )
}

pub(super) fn segment(
    key: &str,
    back: &str,
    name: &str,
    choices: &[(&str, &str)],
    selected: &str,
    disabled: bool,
) -> String {
    let buttons: String = choices.iter().map(|(value, label)| format!(
        r#"<button type="submit" name="value" value="{value}" aria-pressed="{}" {}>{}</button>"#,
        selected == *value, if disabled { "disabled" } else { "" }, esc(label),
    )).collect();
    format!(
        r#"<form class="segment" aria-label="{}" method="post" action="{}"><!--sid-form-token-->{buttons}</form>"#,
        esc(name),
        action(key, back)
    )
}

pub(super) fn card(rows: &str) -> String {
    format!(r#"<div class="card">{rows}</div>"#)
}

pub(super) fn form(key: &str, back: &str, fields: &str, label: &str) -> String {
    format!(
        r#"<form class="form-controls" method="post" action="{}"><!--sid-form-token-->{fields}<button class="button" type="submit">{}</button></form>"#,
        esc(&action(key, back)),
        esc(label),
    )
}

pub(super) fn input(name: &str, label: &str, value: &str, placeholder: &str) -> String {
    format!(
        r#"<input class="field" name="{}" aria-label="{}" value="{}" placeholder="{}" maxlength="1000">"#,
        esc(name),
        esc(label),
        esc(value),
        esc(placeholder),
    )
}

pub(super) fn hidden(name: &str, value: &str) -> String {
    format!(
        r#"<input type="hidden" name="{}" value="{}">"#,
        esc(name),
        esc(value)
    )
}

pub(super) fn select(name: &str, label: &str, choices: &[(&str, &str)], selected: &str) -> String {
    let options: String = choices
        .iter()
        .map(|(value, label)| option(value, label, *value == selected))
        .collect();
    format!(
        r#"<label class="menu"><select name="{}" aria-label="{}">{options}</select>{}</label>"#,
        esc(name),
        esc(label),
        icon("chevron-down", 12),
    )
}

pub(super) fn confirm(key: &str, value: &str, back: &str, label: &str, question: &str) -> String {
    let form = submit(key, value, back, label);
    format!(
        r#"<details class="confirm"><summary class="button">{}</summary><div><p>{}</p>{form}</div></details>"#,
        esc(label),
        esc(question),
    )
}
