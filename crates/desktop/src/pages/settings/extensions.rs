use engine_cef::Extension;

use super::controls::{card, group, row, submit};

pub(super) fn page(extensions: &[Extension], guest: bool) -> String {
    if guest {
        return card(&row("Extensions are available in regular profiles", "", ""));
    }
    let actions = [
        ("Chrome Web Store", "store", "Open Store"),
        ("Manage Extensions", "manager", "Open Manager"),
        ("Keyboard Shortcuts", "shortcuts", "Open Shortcuts"),
    ]
    .map(|(title, target, label)| {
        row(
            title,
            "",
            &submit("open-extensions", target, "extensions", label),
        )
    })
    .concat();
    let installed = if extensions.is_empty() {
        row("No installed extensions", "", "")
    } else {
        extensions
            .iter()
            .map(|extension| {
                row(
                    &extension.name,
                    &extension.version,
                    &submit("open-extensions", &extension.id, "extensions", "Details"),
                )
            })
            .collect()
    };
    card(&actions) + &group("Installed extensions", "", &installed)
}
