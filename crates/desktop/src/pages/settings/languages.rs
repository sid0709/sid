use browser_core::{TRANSLATION_LANGUAGES, translation_language};

use super::{PageSnapshot, controls::*, esc};
use crate::locale::t;

/// The language of Sid's own menus and bars.
fn sid_language(snap: &PageSnapshot) -> String {
    let choices: Vec<(&str, &str)> = browser_core::UiLanguage::OPTIONS
        .iter()
        .map(|(_, key, name)| (*key, *name))
        .collect();
    card(&row(
        "Sid’s language",
        "The menus, context menus and bars of Sid itself. Applies when Sid starts again; settings pages are in English for now.",
        &popup(
            "ui-language",
            "languages",
            "Sid’s language",
            &choices,
            snap.ui_language.key(),
        ),
    ))
}

pub(super) fn page(snap: &PageSnapshot) -> String {
    let web = &snap.preferences.web;
    let translation = [
        row(
            "Use Google Translate",
            "Enable Translate commands. Page text is sent to Google when you use them.",
            &switch(
                "page-translation",
                "languages",
                "Use Google Translate",
                web.page_translation,
            ),
        ),
        row(
            "Translate pages into",
            "The language offered first when you choose Translate.",
            &popup(
                "translation-target",
                "languages",
                "Translate pages into",
                TRANSLATION_LANGUAGES,
                &web.translation_target,
            ),
        ),
    ]
    .concat();
    let spellcheck = [
        row(
            "Spell check",
            "Check for spelling errors when you type on web pages.",
            &switch("spellcheck", "languages", "Spell check", web.spellcheck),
        ),
        row(
            "Customize spell check",
            "Add a word to Chromium’s dictionary for this profile.",
            &form(
                "spellcheck-add",
                "languages",
                &input("value", "Word", "", "Add a new word"),
                "Add",
            ),
        ),
    ]
    .concat();
    let current = &snap.preferences.agent.answer_language;
    let mut choices = vec![("", "The language you write in")];
    choices.extend(
        web.languages
            .iter()
            .filter_map(|code| translation_language(code)),
    );
    if let Some(choice) = translation_language(current)
        && !choices.contains(&choice)
    {
        choices.push(choice);
    }
    let answers = card(&row(
        "Answers in",
        "The language Sid uses for its replies.",
        &popup(
            "agent-answer-language",
            "languages",
            "Answers in",
            &choices,
            current,
        ),
    ));
    sid_language(snap)
        + &preferred(&web.languages)
        + &answers
        + &card(&translation)
        + &card(&spellcheck)
}

fn preferred(languages: &[String]) -> String {
    let mut codes = TRANSLATION_LANGUAGES.to_vec();
    codes.extend([
        ("en-US", "English (United States)"),
        ("en-GB", "English (United Kingdom)"),
        ("pt-BR", "Portuguese (Brazil)"),
    ]);
    let suggestions: String = codes
        .iter()
        .map(|&(code, label)| format!(r#"<option value="{code}">{}</option>"#, esc(t(label))))
        .collect();
    let input = format!(
        r#"<label>{} <input class="field" name="value" list="language-codes" required maxlength="60" placeholder="{}"></label><datalist id="language-codes">{suggestions}</datalist>"#,
        esc(t("Language")),
        esc(t("Language code, such as en-US")),
    );
    let action = action("language-add", "languages");
    let editor = format!(
        r#"<form method="post" action="{action}"><!--sid-form-token--><div class="sheet-fields">{input}</div><div class="sheet-actions">{}<button class="button primary">{}</button></div></form>"#,
        cancel_button(),
        esc(t("Add")),
    );
    let mut rows = row(
        "Your languages",
        "Add the languages you read, in the order you prefer them. Websites use this order.",
        &sheet("Add a language", "Add a language", "", &editor, None),
    );
    for (index, code) in languages.iter().enumerate() {
        let name =
            translation_language(code).map_or_else(|| data(code), |(_, name)| Text::Words(name));
        rows.push_str(&row(
            name,
            code,
            &format!(
                r#"<div class="form-controls">{}{}</div>"#,
                if index == 0 {
                    String::new()
                } else {
                    submit("language-earlier", code, "languages", "Move up")
                },
                icon_submit(
                    "language-remove",
                    code,
                    "languages",
                    "Remove",
                    "trash",
                    false
                )
            ),
        ));
    }
    card(&rows)
}
