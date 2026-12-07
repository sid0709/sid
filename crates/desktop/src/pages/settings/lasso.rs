use browser_core::{LassoHotkey, LassoMode, LassoPreferences, LassoShortcut};

use super::{PageSnapshot, controls::*, esc};
use crate::locale::t;

pub(super) fn page(snap: &PageSnapshot) -> String {
    let prefs = &snap.preferences.lasso;
    let text = row(
        "Enable on text selection",
        "Drag over text, then click the blue dot.",
        &switch(
            "lasso-selection",
            "lasso",
            "Enable on text selection",
            prefs.selection,
        ),
    );
    let keys = LassoHotkey::OPTIONS.map(|(_, value, label)| (value, label));
    let hotkey = row(
        "Hotkey",
        "Press the selected key twice and draw a circle.",
        &popup("lasso-hotkey", "lasso", "Hotkey", &keys, prefs.hotkey.key()),
    );
    let area = row(
        "Enable on lasso selection",
        "",
        &switch(
            "lasso-area",
            "lasso",
            "Enable on lasso selection",
            prefs.area,
        ),
    );
    let intro = card(&row(
        "Select and take action",
        "Drag over text, or press the hotkey twice and draw a circle, to ask the agent about it or run a shortcut.",
        r#"<span class="lasso-preview" aria-hidden="true"><i></i><b></b></span>"#,
    ));
    let reset = card(&row(
        "Restore the default shortcuts",
        "Puts back Summarize, Translate, Copy code and Search image if you took them out.",
        &confirm(
            "lasso-reset",
            "confirm",
            "lasso",
            "Restore",
            "Restore the default Lasso shortcuts?",
        ),
    ));
    [
        intro,
        group("Text selection", "", &text),
        shortcuts(prefs, LassoMode::Text),
        group("Lasso selection", "", &(area + &hotkey)),
        shortcuts(prefs, LassoMode::Area),
        reset,
        format!(
            r#"<details class="lasso-prompts"><summary>{}</summary>{}{}</details>"#,
            esc(t("Customize Ask Sid prompts")),
            prompt(
                "lasso-text-prompt",
                "Text selection prompt",
                &prefs.selection_prompt
            ),
            prompt(
                "lasso-area-prompt",
                "Lasso selection prompt",
                &prefs.area_prompt
            ),
        ),
    ]
    .concat()
}

fn prompt(key: &str, title: &'static str, value: &str) -> String {
    row(
        title,
        "",
        &form(
            key,
            "lasso",
            &input("value", title, value, "What should Sid do?"),
            "Save",
        ),
    )
}

fn shortcuts(prefs: &LassoPreferences, mode: LassoMode) -> String {
    let glyph = match mode {
        LassoMode::Text => "translate",
        LassoMode::Area => "lasso",
    };
    let entries: String = prefs
        .shortcuts
        .iter()
        .filter(|shortcut| shortcut.mode == mode)
        .map(|shortcut| {
            format!(
                r#"<div class="row lasso-shortcut">{icon}<span>{name}</span>{menu}</div>"#,
                icon = icon(glyph, 15),
                name = esc(&shortcut.name),
                menu = editor(mode, Some(shortcut)),
            )
        })
        .collect();
    card(&format!(
        r#"{entries}<div class="row lasso-add">{}</div>"#,
        editor(mode, None),
    ))
}

fn editor(mode: LassoMode, shortcut: Option<&LassoShortcut>) -> String {
    let action = action("lasso-save-shortcut", "lasso");
    let (name, prompt, checked) = shortcut.map_or(("", "", ""), |item| {
        (
            item.name.as_str(),
            item.prompt.as_str(),
            if item.copy_answer { " checked" } else { "" },
        )
    });
    let fields = format!(
        r#"<div class="sheet-fields">
<label>{} <input class="field" name="name" value="{}" maxlength="50" required></label>
<label>{} <textarea class="field" name="value" rows="4" maxlength="1000" required>{}</textarea></label>
<label class="check-row"><input type="checkbox" name="copy"{checked}> {}</label>
<p>{}</p>
</div>"#,
        esc(t("Name")),
        esc(name),
        esc(t("Prompt")),
        esc(prompt),
        esc(t("Copy the answer")),
        esc(t(
            "Use {language} in the prompt to insert your preferred language."
        )),
    );
    let body = format!(
        r#"<form action="{action}" method="post"><!--sid-form-token-->{}{}{fields}<div class="sheet-actions">{}<button class="button primary">{}</button></div></form>"#,
        hidden("mode", mode.key()),
        hidden(
            "id",
            &shortcut.map(|item| item.id.to_string()).unwrap_or_default()
        ),
        cancel_button(),
        esc(t("Save")),
    );
    if let Some(shortcut) = shortcut {
        let remove = submit(
            "lasso-remove-shortcut",
            &shortcut.id.to_string(),
            "lasso",
            "Remove shortcut",
        );
        let body = body + &format!(r#"<div class="sheet-actions">{remove}</div>"#);
        sheet(
            "Edit shortcut",
            "Edit shortcut",
            "",
            &body,
            Some("ellipsis"),
        )
    } else {
        sheet("Add shortcut", "Add shortcut", "", &body, None)
    }
}
