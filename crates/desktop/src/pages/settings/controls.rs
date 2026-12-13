//! The parts a settings page is made of. Every text a part shows (a title, a detail, a label, a
//! placeholder) is a `Text`: Sid's own words, as a string literal, come out in the language of
//! Sid's screens; anything else has to say what it is (see `text.rs`).

use super::esc;
pub(super) use super::text::{IntoText, Text, data, join, phrase};

pub(super) fn icon(name: &str, size: u8) -> String {
    super::icons::icon(name, size, 1.8)
}

pub(super) fn group<'a>(title: impl IntoText<'a>, detail: impl IntoText<'a>, rows: &str) -> String {
    let detail = detail.into_text();
    let description = if detail.is_empty() {
        String::new()
    } else {
        format!("<p>{}</p>", detail.html())
    };
    format!(
        r#"<section class="section"><div class="section-head"><h2>{}</h2>{description}</div><div class="card">{rows}</div></section>"#,
        title.into_text().html()
    )
}

pub(super) fn description<'a>(title: impl IntoText<'a>, detail: impl IntoText<'a>) -> String {
    let detail = detail.into_text();
    let detail = if detail.is_empty() {
        String::new()
    } else {
        format!(r#"<span class="detail">{}</span>"#, detail.html())
    };
    format!(
        r#"<div class="texts"><strong>{}</strong>{detail}</div>"#,
        title.into_text().html()
    )
}

pub(super) fn row<'a>(
    title: impl IntoText<'a>,
    detail: impl IntoText<'a>,
    control: &str,
) -> String {
    format!(
        r#"<div class="row">{}{control}</div>"#,
        description(title, detail)
    )
}

pub(super) fn row_link<'a>(
    title: impl IntoText<'a>,
    detail: impl IntoText<'a>,
    href: &str,
) -> String {
    format!(
        r#"<a class="row row-link" href="{}">{}<span class="link-arrow">{}</span></a>"#,
        esc(href),
        description(title, detail),
        icon("chevron-right", 14)
    )
}

/// A row that posts `value` to `key`, drawn as a link row with its chevron.
pub(super) fn row_button<'a>(
    key: &str,
    value: &str,
    back: &str,
    title: impl IntoText<'a>,
) -> String {
    format!(
        r#"<form class="row-form" method="post" action="{}"><!--sid-form-token--><button class="row row-link row-button" type="submit" name="value" value="{}">{}<span class="link-arrow">{}</span></button></form>"#,
        esc(&action(key, back)),
        esc(value),
        description(title, ""),
        icon("chevron-right", 14)
    )
}

pub(super) fn action(key: &str, back: &str) -> String {
    format!("sid://settings/apply/{key}?back={back}")
}

pub(super) fn on(enabled: bool) -> &'static str {
    if enabled { "on" } else { "off" }
}

pub(super) fn switch<'a>(key: &str, back: &str, label: impl IntoText<'a>, enabled: bool) -> String {
    format!(
        r#"<form class="inline-form" method="post" action="{}"><!--sid-form-token--><button class="switch" role="switch" type="submit" name="value" value="{}" aria-label="{}" aria-checked="{enabled}"></button></form>"#,
        esc(&action(key, back)),
        on(!enabled),
        label.into_text().html(),
    )
}

/// A switch that shows a choice made elsewhere and cannot be pressed.
pub(super) fn locked_switch<'a>(label: impl IntoText<'a>, enabled: bool) -> String {
    format!(
        r#"<button class="switch" role="switch" type="button" aria-label="{}" aria-checked="{enabled}" disabled></button>"#,
        label.into_text().html(),
    )
}

pub(super) fn submit<'a>(key: &str, value: &str, back: &str, label: impl IntoText<'a>) -> String {
    format!(
        r#"<form class="inline-form" method="post" action="{}"><!--sid-form-token--><button class="button" type="submit" name="value" value="{value}">{}</button></form>"#,
        esc(&action(key, back)),
        label.into_text().html(),
        value = esc(value),
    )
}

pub(super) fn option<'a>(value: &str, label: impl IntoText<'a>, selected: bool) -> String {
    format!(
        r#"<option value="{value}" {}>{}</option>"#,
        if selected { "selected" } else { "" },
        label.into_text().html(),
        value = esc(value),
    )
}

pub(super) fn segment<'a, L: IntoText<'a> + Clone>(
    key: &str,
    back: &str,
    name: impl IntoText<'a>,
    choices: &[(&str, L)],
    selected: &str,
    disabled: bool,
) -> String {
    let buttons: String = choices.iter().map(|(value, label)| format!(
        r#"<button type="submit" name="value" value="{value}" aria-pressed="{}" {}>{}</button>"#,
        selected == *value, if disabled { "disabled" } else { "" }, label.clone().into_text().html(),
    )).collect();
    format!(
        r#"<form class="segment" aria-label="{}" method="post" action="{}"><!--sid-form-token-->{buttons}</form>"#,
        name.into_text().html(),
        esc(&action(key, back))
    )
}

pub(super) fn card(rows: &str) -> String {
    format!(r#"<div class="card">{rows}</div>"#)
}

pub(super) fn form<'a>(key: &str, back: &str, fields: &str, label: impl IntoText<'a>) -> String {
    format!(
        r#"<form class="form-controls" method="post" action="{}"><!--sid-form-token-->{fields}<button class="button" type="submit">{}</button></form>"#,
        esc(&action(key, back)),
        label.into_text().html(),
    )
}

pub(super) fn input<'a>(
    name: &str,
    label: impl IntoText<'a>,
    value: &str,
    placeholder: impl IntoText<'a>,
) -> String {
    format!(
        r#"<input class="field" name="{}" aria-label="{}" value="{}" placeholder="{}" maxlength="1000">"#,
        esc(name),
        label.into_text().html(),
        esc(value),
        placeholder.into_text().html(),
    )
}

pub(super) fn hidden(name: &str, value: &str) -> String {
    format!(
        r#"<input type="hidden" name="{}" value="{}">"#,
        esc(name),
        esc(value)
    )
}

pub(super) fn select<'a, L: IntoText<'a> + Clone>(
    name: &str,
    label: impl IntoText<'a>,
    choices: &[(&str, L)],
    selected: &str,
) -> String {
    let options: String = choices
        .iter()
        .map(|(value, label)| option(value, label.clone(), *value == selected))
        .collect();
    format!(
        r#"<label class="menu"><select name="{}" aria-label="{}">{options}</select>{}</label>"#,
        esc(name),
        label.into_text().html(),
        icon("chevron-down", 12),
    )
}

pub(super) fn confirm<'a>(
    key: &str,
    value: &str,
    back: &str,
    label: impl IntoText<'a>,
    question: impl IntoText<'a>,
) -> String {
    let label = label.into_text();
    let action = esc(&action(key, back));
    let form = format!(
        r#"<form class="inline-form" method="post" action="{action}"><!--sid-form-token--><button class="button primary" name="value" value="{}">{}</button></form>"#,
        esc(value),
        label.html(),
    );
    let actions = format!(
        r#"<div class="sheet-actions">{}{form}</div>"#,
        cancel_button()
    );
    sheet(label.clone(), label, question, &actions, None)
}

pub(super) fn popup<'a, L: IntoText<'a> + Clone>(
    key: &str,
    back: &str,
    label: impl IntoText<'a>,
    choices: &[(&str, L)],
    selected: &str,
) -> String {
    format!(
        r#"<form class="inline-form auto-select" method="post" action="{}"><!--sid-form-token-->{}<button type="submit" hidden>{}</button></form>"#,
        esc(&action(key, back)),
        select("value", label, choices, selected),
        "Save".into_text().html(),
    )
}

pub(super) fn sheet<'a>(
    button: impl IntoText<'a>,
    title: impl IntoText<'a>,
    detail: impl IntoText<'a>,
    content: &str,
    glyph: Option<&str>,
) -> String {
    let button = button.into_text().html();
    let trigger = match glyph {
        Some(glyph) => format!(
            r#"<button type="button" class="icon-button" data-open-sheet aria-label="{button}" title="{button}">{}</button>"#,
            icon(glyph, 15)
        ),
        None => {
            format!(r#"<button type="button" class="button" data-open-sheet>{button}</button>"#)
        }
    };
    let detail = detail.into_text();
    let description = if detail.is_empty() {
        String::new()
    } else {
        format!("<p>{}</p>", detail.html())
    };
    let title = title.into_text().html();
    format!(
        r#"<span class="sheet-control">{trigger}<dialog class="sheet" aria-label="{title}"><h2>{title}</h2>{description}{content}</dialog></span>"#,
    )
}

pub(super) fn cancel_button() -> String {
    format!(
        r#"<button type="button" class="button" data-close-sheet>{}</button>"#,
        "Cancel".into_text().html()
    )
}

pub(super) fn icon_submit<'a>(
    key: &str,
    value: &str,
    back: &str,
    label: impl IntoText<'a>,
    glyph: &str,
    disabled: bool,
) -> String {
    let label = label.into_text().html();
    format!(
        r#"<form class="inline-form" method="post" action="{}"><!--sid-form-token--><button class="icon-button" name="value" value="{}" aria-label="{label}" title="{label}" {}>{}</button></form>"#,
        esc(&action(key, back)),
        esc(value),
        if disabled { "disabled" } else { "" },
        icon(glyph, 15),
    )
}
