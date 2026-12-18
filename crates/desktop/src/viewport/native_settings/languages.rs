//! Settings > Languages in GPUI: Sid's own language, the languages you read (added in a sheet),
//! the language of the agent's answers, Google Translate, and spell check. Its rows, words and
//! changes are the page's (`pages/settings/languages.rs`).

use browser_core::{TRANSLATION_LANGUAGES, UiLanguage, translation_language};
use design_tokens::{radius, text};
use gpui::{AnyElement, Context, SharedString, div, prelude::*, px};

use super::{
    Look,
    forms::{icon_button, primary_button, sheet as sheet_over},
    parts::{button, card, row},
    wire::{
        button_row, close_sheet, form_field, form_row, menu_for, open_sheet, send_form, set,
        set_and_close, switch_row,
    },
};
use crate::{
    locale::t,
    pages::PageSnapshot,
    window::{BrowserWindow, SettingsForm},
};

/// The sheet that adds a language you read.
const ADD_LANGUAGE: &str = "language-add";

/// A menu of the languages `languages`, by code, each said in the language of Sid's screens.
fn named(languages: &[(&'static str, &'static str)]) -> Vec<(&'static str, SharedString)> {
    languages
        .iter()
        .map(|&(code, name)| (code, t(name).into()))
        .collect()
}

pub(super) fn render(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    let web = &snap.preferences.web;
    let (tk, medium) = (look.tk, look.medium);
    let screens: Vec<(&'static str, &'static str)> = UiLanguage::OPTIONS
        .iter()
        .map(|(_, key, name)| (*key, *name))
        .collect();
    let sid = row(
        tk,
        medium,
        t("Sid’s language"),
        Some(t("The menus, context menus and bars of Sid itself. Applies when Sid starts again; settings pages are in English for now.").into()),
        vec![
            menu_for(
                look,
                cx,
                ("ui-language".into(), "ui-language"),
                Vec::new(),
                &named(&screens),
                snap.ui_language.key(),
            )
            .into_any_element(),
        ],
    );
    let mut yours = vec![button_row(
        look,
        "languages-add",
        (
            "Your languages",
            Some(t("Add the languages you read, in the order you prefer them. Websites use this order.").into()),
        ),
        "Add a language",
        open_sheet(cx, ADD_LANGUAGE),
    )];
    for (index, code) in web.languages.iter().enumerate() {
        let name: SharedString = translation_language(code)
            .map_or_else(|| code.clone().into(), |(_, name)| t(name).into());
        let mut controls = Vec::new();
        if index > 0 {
            let earlier = button(
                tk,
                medium,
                ("language-earlier", index),
                t("Move up"),
                set(cx, "language-earlier", code.clone()),
            );
            controls.push(earlier.into_any_element());
        }
        let remove = icon_button(
            tk,
            ("language-remove", index),
            "trash",
            set(cx, "language-remove", code.clone()),
        );
        controls.push(remove.into_any_element());
        yours.push(row(tk, medium, name, Some(code.clone().into()), controls));
    }
    let current = &snap.preferences.agent.answer_language;
    let mut choices: Vec<(&'static str, &'static str)> = vec![("", "The language you write in")];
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
    let answers = row(
        tk,
        medium,
        t("Answers in"),
        Some(t("The language Sid uses for its replies.").into()),
        vec![
            menu_for(
                look,
                cx,
                ("agent-answer-language".into(), "agent-answer-language"),
                Vec::new(),
                &named(&choices),
                current,
            )
            .into_any_element(),
        ],
    );
    let translation = vec![
        switch_row(
            look,
            cx,
            "page-translation",
            (
                "Use Google Translate",
                Some(
                    t("Enable Translate commands. Page text is sent to Google when you use them.")
                        .into(),
                ),
            ),
            web.page_translation,
        ),
        row(
            tk,
            medium,
            t("Translate pages into"),
            Some(t("The language offered first when you choose Translate.").into()),
            vec![
                menu_for(
                    look,
                    cx,
                    ("translation-target".into(), "translation-target"),
                    Vec::new(),
                    &named(TRANSLATION_LANGUAGES),
                    &web.translation_target,
                )
                .into_any_element(),
            ],
        ),
    ];
    let word = SettingsForm {
        id: "spellcheck-add".into(),
        key: "spellcheck-add",
        fixed: Vec::new(),
        fields: vec![("value", SharedString::default())],
    };
    let spellcheck = vec![
        switch_row(
            look,
            cx,
            "spellcheck",
            (
                "Spell check",
                Some(t("Check for spelling errors when you type on web pages.").into()),
            ),
            web.spellcheck,
        ),
        form_row(
            look,
            cx,
            (
                "Customize spell check",
                Some(t("Add a word to Chromium’s dictionary for this profile.").into()),
            ),
            &word,
            &[("value", t("Add a new word"), px(180.))],
            "Add",
        ),
    ];
    vec![
        card(tk, vec![sid]).into_any_element(),
        card(tk, yours).into_any_element(),
        card(tk, vec![answers]).into_any_element(),
        card(tk, translation).into_any_element(),
        card(tk, spellcheck).into_any_element(),
    ]
}

/// The sheet that adds a language, when it is open: a field for any code, and the languages Sid
/// knows that are not among yours yet, each added as it is pressed.
pub(super) fn sheet(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Option<AnyElement> {
    let open = look.browser.settings_sheet.as_ref()?;
    if open.as_ref() != ADD_LANGUAGE {
        return None;
    }
    let (tk, medium) = (look.tk, look.medium);
    let form = SettingsForm {
        id: ADD_LANGUAGE.into(),
        key: "language-add",
        fixed: Vec::new(),
        fields: vec![("value", SharedString::default())],
    };
    let field = form_field(
        look,
        cx,
        &form,
        ("value", t("Language code, such as en-US"), px(384.)),
    );
    let mut known = TRANSLATION_LANGUAGES.to_vec();
    known.extend([
        ("en-US", "English (United States)"),
        ("en-GB", "English (United Kingdom)"),
        ("pt-BR", "Portuguese (Brazil)"),
    ]);
    let yours = &snap.preferences.web.languages;
    let offered = known
        .into_iter()
        .filter(|(code, _)| !yours.iter().any(|language| language == code))
        .enumerate()
        .map(|(index, (code, name))| {
            div()
                .id(("language-offered", index))
                .flex_none()
                .h(px(34.))
                .px(px(10.))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.))
                .rounded(radius::SMALL)
                .cursor_pointer()
                .hover(move |style| style.bg(tk.fill_hover))
                .on_click(set_and_close(cx, "language-add", code))
                .child(div().truncate().child(t(name)))
                .child(div().flex_none().text_color(tk.ink_tertiary).child(code))
        });
    let list = div()
        .id("languages-offered")
        .max_h(px(220.))
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .text_size(text::DETAIL.size)
        .line_height(text::DETAIL.line_height)
        .children(offered);
    let actions = vec![
        button(tk, medium, "sheet-cancel", t("Cancel"), close_sheet(cx)).into_any_element(),
        primary_button(tk, medium, "sheet-add", t("Add"), send_form(cx, &form)).into_any_element(),
    ];
    Some(
        sheet_over(
            tk,
            (t("Add a language").into(), None),
            vec![field, list.into_any_element()],
            actions,
        )
        .into_any_element(),
    )
}
