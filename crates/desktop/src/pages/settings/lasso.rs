use super::{PageSnapshot, controls::*};

pub(super) fn page(snap: &PageSnapshot) -> String {
    let prefs = &snap.preferences.lasso;
    let primary = if cfg!(target_os = "macos") {
        "⌘"
    } else {
        "Ctrl+"
    };
    let selection = group(
        "Text selection",
        "",
        &[
            row(
                "Enable text selection",
                &format!(
                    "Select text, then press {primary}Shift+E or use Ask Sid About Selection."
                ),
                &switch(
                    "lasso-selection",
                    "lasso",
                    "Enable text selection",
                    prefs.selection,
                ),
            ),
            prompt("lasso-text-prompt", &prefs.selection_prompt),
        ]
        .concat(),
    );
    let area = group(
        "Area selection",
        "",
        &[
            row(
                "Enable area selection",
                &format!("Press {primary}Shift+L and drag over the part of the page to read."),
                &switch("lasso-area", "lasso", "Enable area selection", prefs.area),
            ),
            prompt("lasso-area-prompt", &prefs.area_prompt),
        ]
        .concat(),
    );
    selection
        + &area
        + &card(&row(
            "Restore the default shortcuts",
            "",
            &submit("lasso-reset", "confirm", "lasso", "Restore"),
        ))
}

fn prompt(key: &str, value: &str) -> String {
    row(
        "Agent prompt",
        "Review the text and prompt in the Agent Panel before sending.",
        &form(
            key,
            "lasso",
            &input("value", "Agent prompt", value, "What should Sid do?"),
            "Save",
        ),
    )
}
