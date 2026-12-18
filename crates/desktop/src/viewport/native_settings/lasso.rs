//! Settings > Lasso in GPUI: asking about a selection of text or a circled area, the hotkey that
//! draws one, the shortcuts of each (added or edited in a sheet), putting back the default ones
//! behind a question, and the prompts of Ask Sid (shown on asking). Its rows, words and changes are
//! the page's (`pages/settings/lasso.rs`).

use browser_core::{LassoHotkey, LassoMode, LassoPreferences};
use design_ui::{Checkbox, Labeled, icon};
use gpui::{AnyElement, ClickEvent, Context, SharedString, prelude::*, px};

use super::{
    Look,
    forms::{primary_button, sheet as sheet_over},
    parts::{button, card, group, led_row, link_row, plain, row},
    wire::{
        button_row, close_sheet, confirm_sheet, form_field, form_row, menu_for, named, open_sheet,
        send_form, set_and_close, switch_row,
    },
};
use crate::{
    locale::t,
    pages::PageSnapshot,
    window::{BrowserWindow, SettingsForm},
};

/// The sheets: a shortcut of a mode added or edited (`text:` or `area:` and its id after this), and
/// the question before the default shortcuts are put back.
const SHORTCUT: &str = "lasso-shortcut:";
const RESET: &str = "lasso-reset";
/// Whether the prompts are shown, picked in the window.
const PROMPTS: &str = "lasso-prompts";

pub(super) fn render(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    let (tk, medium) = (look.tk, look.medium);
    let prefs = &snap.preferences.lasso;
    let keys: Vec<(&'static str, SharedString)> =
        named(&LassoHotkey::OPTIONS.map(|(_, value, label)| (value, label)));
    let hotkey = menu_for(
        look,
        cx,
        ("lasso-hotkey".into(), "lasso-hotkey"),
        Vec::new(),
        &keys,
        prefs.hotkey.key(),
    );
    let shown = look
        .browser
        .settings_fields
        .pick(PROMPTS, "shown")
        .is_some_and(|value| value.as_ref() == "on");
    let toggle = cx.listener(move |view, _: &ClickEvent, _, cx| {
        view.pick_settings_value(
            PROMPTS.into(),
            "shown",
            if shown { "off" } else { "on" }.into(),
            cx,
        );
    });
    let mut prompts = vec![link_row(
        tk,
        medium,
        "lasso-prompts",
        (t("Customize Ask Sid prompts").into(), None),
        None,
        toggle,
    )];
    if shown {
        for (key, title, value) in [
            (
                "lasso-text-prompt",
                "Text selection prompt",
                &prefs.selection_prompt,
            ),
            (
                "lasso-area-prompt",
                "Lasso selection prompt",
                &prefs.area_prompt,
            ),
        ] {
            let form = SettingsForm {
                id: key.into(),
                key,
                fixed: Vec::new(),
                fields: vec![("value", value.clone().into())],
            };
            prompts.push(form_row(
                look,
                cx,
                (title, None),
                &form,
                &[("value", t("What should Sid do?"), px(260.))],
                "Save",
            ));
        }
    }
    vec![
        card(
            tk,
            vec![row(
                tk,
                medium,
                t("Select and take action"),
                Some(t("Drag over text, or press the hotkey twice and draw a circle, to ask the agent about it or run a shortcut.").into()),
                Vec::new(),
            )],
        )
        .into_any_element(),
        group(
            tk,
            t("Text selection"),
            "",
            card(
                tk,
                vec![switch_row(
                    look,
                    cx,
                    "lasso-selection",
                    ("Enable on text selection", Some(t("Drag over text, then click the blue dot.").into())),
                    prefs.selection,
                )],
            ),
        )
        .into_any_element(),
        shortcuts(prefs, LassoMode::Text, look, cx),
        group(
            tk,
            t("Lasso selection"),
            "",
            card(
                tk,
                vec![
                    switch_row(look, cx, "lasso-area", ("Enable on lasso selection", None), prefs.area),
                    row(
                        tk,
                        medium,
                        t("Hotkey"),
                        Some(t("Press the selected key twice and draw a circle.").into()),
                        vec![hotkey.into_any_element()],
                    ),
                ],
            ),
        )
        .into_any_element(),
        shortcuts(prefs, LassoMode::Area, look, cx),
        card(
            tk,
            vec![button_row(
                look,
                "lasso-reset",
                (
                    "Restore the default shortcuts",
                    Some(t("Puts back Summarize, Translate, Copy code and Search image if you took them out.").into()),
                ),
                "Restore",
                open_sheet(cx, RESET),
            )],
        )
        .into_any_element(),
        card(tk, prompts).into_any_element(),
    ]
}

/// The shortcuts of one mode, each to edit, and adding one.
fn shortcuts(
    prefs: &LassoPreferences,
    mode: LassoMode,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> AnyElement {
    let (tk, medium) = (look.tk, look.medium);
    let glyph = match mode {
        LassoMode::Text => "settings/translate",
        LassoMode::Area => "settings/lasso",
    };
    let mut rows: Vec<AnyElement> = prefs
        .shortcuts
        .iter()
        .filter(|shortcut| shortcut.mode == mode)
        .map(|shortcut| {
            let edit = button(
                tk,
                medium,
                SharedString::from(format!("lasso-edit-{}", shortcut.id)),
                t("Edit shortcut"),
                open_sheet(cx, format!("{SHORTCUT}{}:{}", mode.key(), shortcut.id)),
            );
            led_row(
                tk,
                medium,
                icon(glyph, px(15.), tk.ink_icon),
                shortcut.name.clone(),
                None,
                vec![edit.into_any_element()],
            )
        })
        .collect();
    rows.push(button_row(
        look,
        match mode {
            LassoMode::Text => "lasso-add-text",
            LassoMode::Area => "lasso-add-area",
        },
        ("Add shortcut", None),
        "Add shortcut",
        open_sheet(cx, format!("{SHORTCUT}{}:", mode.key())),
    ));
    card(tk, rows).into_any_element()
}

/// The sheet open over Lasso, if one is.
pub(super) fn sheet(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Option<AnyElement> {
    let open = look.browser.settings_sheet.clone()?;
    if open.as_ref() == RESET {
        return Some(confirm_sheet(
            look,
            cx,
            ("lasso-reset", "confirm"),
            ("Restore", "Restore the default Lasso shortcuts?"),
        ));
    }
    let (mode_key, id) = open.strip_prefix(SHORTCUT)?.split_once(':')?;
    let shortcut = snap
        .preferences
        .lasso
        .shortcuts
        .iter()
        .find(|shortcut| shortcut.id.to_string() == id);
    let (tk, medium) = (look.tk, look.medium);
    let copy = look
        .browser
        .settings_fields
        .pick(&open, "copy")
        .map_or(shortcut.is_some_and(|item| item.copy_answer), |value| {
            value.as_ref() == "on"
        });
    let mut fixed: Vec<(&'static str, SharedString)> = vec![
        ("mode", mode_key.to_owned().into()),
        ("id", id.to_owned().into()),
    ];
    if copy {
        fixed.push(("copy", "on".into()));
    }
    let form = SettingsForm {
        id: open.clone(),
        key: "lasso-save-shortcut",
        fixed,
        fields: vec![
            (
                "name",
                shortcut.map_or_else(SharedString::default, |item| item.name.clone().into()),
            ),
            (
                "value",
                shortcut.map_or_else(SharedString::default, |item| item.prompt.clone().into()),
            ),
        ],
    };
    let toggle = {
        let open = open.clone();
        cx.listener(move |view, _: &ClickEvent, _, cx| {
            view.pick_settings_value(
                open.clone(),
                "copy",
                if copy { "off" } else { "on" }.into(),
                cx,
            );
        })
    };
    let body = vec![
        Labeled::new(
            plain(tk),
            t("Name"),
            form_field(look, cx, &form, ("name", "", px(384.))),
        )
        .into_any_element(),
        Labeled::new(
            plain(tk),
            t("Prompt"),
            form_field(look, cx, &form, ("value", "", px(384.))),
        )
        .hint(t(
            "Use {language} in the prompt to insert your preferred language.",
        ))
        .into_any_element(),
        row(
            tk,
            medium,
            t("Copy the answer"),
            None,
            vec![
                Checkbox::new(plain(tk), "lasso-copy", copy)
                    .on_click(toggle)
                    .into_any_element(),
            ],
        ),
    ];
    let mut actions =
        vec![button(tk, medium, "sheet-cancel", t("Cancel"), close_sheet(cx)).into_any_element()];
    if let Some(shortcut) = shortcut {
        let remove = set_and_close(cx, "lasso-remove-shortcut", shortcut.id.to_string());
        actions.insert(
            0,
            button(tk, medium, "lasso-remove", t("Remove shortcut"), remove).into_any_element(),
        );
    }
    actions.push(
        primary_button(tk, medium, "sheet-save", t("Save"), send_form(cx, &form))
            .into_any_element(),
    );
    let title = if shortcut.is_some() {
        "Edit shortcut"
    } else {
        "Add shortcut"
    };
    Some(sheet_over(tk, (t(title).into(), None), body, actions).into_any_element())
}
