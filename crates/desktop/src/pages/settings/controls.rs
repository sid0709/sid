use super::esc;

pub(super) fn icon(name: &str, size: u8) -> String {
    super::icons::icon(name, size, 1.8)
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
    format!(
        r#"<div class="texts"><strong>{}</strong>{detail}</div>"#,
        esc(title)
    )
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
        esc(&action(key, back)),
        on(!enabled),
        esc(label),
    )
}

pub(super) fn submit(key: &str, value: &str, back: &str, label: &str) -> String {
    format!(
        r#"<form class="inline-form" method="post" action="{}"><!--sid-form-token--><button class="button" type="submit" name="value" value="{value}">{}</button></form>"#,
        esc(&action(key, back)),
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
        esc(&action(key, back))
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
    let action = esc(&action(key, back));
    let form = format!(
        r#"<form class="inline-form" method="post" action="{action}"><!--sid-form-token--><button class="button primary" name="value" value="{}">{}</button></form>"#,
        esc(value),
        esc(label),
    );
    let actions = format!(
        r#"<div class="sheet-actions">{}{form}</div>"#,
        cancel_button()
    );
    sheet(label, label, question, &actions, None)
}

pub(super) fn popup(
    key: &str,
    back: &str,
    label: &str,
    choices: &[(&str, &str)],
    selected: &str,
) -> String {
    format!(
        r#"<form class="inline-form auto-select" method="post" action="{}"><!--sid-form-token-->{}<button type="submit" hidden>Save</button></form>"#,
        esc(&action(key, back)),
        select("value", label, choices, selected),
    )
}

pub(super) fn sheet(
    button: &str,
    title: &str,
    detail: &str,
    content: &str,
    glyph: Option<&str>,
) -> String {
    let trigger = match glyph {
        Some(glyph) => format!(
            r#"<button type="button" class="icon-button" data-open-sheet aria-label="{}" title="{}">{}</button>"#,
            esc(button),
            esc(button),
            icon(glyph, 15)
        ),
        None => format!(
            r#"<button type="button" class="button" data-open-sheet>{}</button>"#,
            esc(button)
        ),
    };
    let description = if detail.is_empty() {
        String::new()
    } else {
        format!("<p>{}</p>", esc(detail))
    };
    format!(
        r#"<span class="sheet-control">{trigger}<dialog class="sheet" aria-label="{}"><h2>{}</h2>{description}{content}</dialog></span>"#,
        esc(title),
        esc(title),
    )
}

pub(super) fn cancel_button() -> &'static str {
    r#"<button type="button" class="button" data-close-sheet>Cancel</button>"#
}

pub(super) fn icon_submit(
    key: &str,
    value: &str,
    back: &str,
    label: &str,
    glyph: &str,
    disabled: bool,
) -> String {
    format!(
        r#"<form class="inline-form" method="post" action="{}"><!--sid-form-token--><button class="icon-button" name="value" value="{}" aria-label="{}" title="{}" {}>{}</button></form>"#,
        esc(&action(key, back)),
        esc(value),
        esc(label),
        esc(label),
        if disabled { "disabled" } else { "" },
        icon(glyph, 15),
    )
}
