//! Settings > Memory Vault: the page. Its script draws the vault from what the
//! window last showed of it, and again as the window tells it of changes; what the person does
//! there goes back to the window as forms (`sid://settings/apply/vault`), which leave the page
//! where it is. The script is not in the page: Settings puts it after its own (see `SCRIPT`).

use serde_json::Value;

use super::{PageSnapshot, controls::*};
use crate::locale::t;

/// The script of the page. The fragments share the page state within a single closure. It runs
/// when the page is shown, in place or not, and what it sets on the document and the window ends
/// with the page (`settingsLife`, in settings.js).
pub(super) const SCRIPT: &str = concat!(
    "(() => {\n",
    include_str!("vault/setup.js"),
    include_str!("vault/rows.js"),
    include_str!("vault/menus.js"),
    include_str!("vault/dialogs.js"),
    include_str!("vault.js"),
    "})();\n",
);

const ANALYZE: &str = "Writes a one-line memo for each file that has none, by reading it and asking the model. Locked files and memos you wrote are left alone.";

pub(super) fn page(snap: &PageSnapshot) -> String {
    if snap.guest {
        return card(&row(
            "Memory vault",
            "The Memory Vault belongs to regular profiles.",
            "",
        ));
    }
    let state = snap.vault.as_deref().unwrap_or("null");
    let profile = serde_json::from_str::<Value>(state)
        .ok()
        .and_then(|view| view["profile"].as_str().map(str::to_owned));
    let head = description("Memory vault", detail(profile.as_deref()));
    // In a script element JSON's `<` is written as an escape, so that no text of the vault can
    // end the element or be taken for the form's token.
    let state = state.replace('<', "\\u003c");
    let reveal = t(if cfg!(target_os = "macos") {
        "Show in Finder"
    } else {
        "Show in Folder"
    });
    let css = include_str!("vault.css");
    let memories = super::memories::section(snap);
    format!(
        r#"{memories}<style>{css}</style>
<div id="vault" data-reveal="{reveal}">
<div class="vc-card vc-notice" data-part="notice" hidden><span class="vc-notice-icon"></span><span class="vc-notice-text"></span><button type="button" class="vc-pill">{ok}</button></div>
<div class="vc-card">
<div class="row vc-head">{head}<div class="vc-actions">
<button type="button" class="vc-pill" data-part="import" aria-haspopup="menu" disabled>{import}</button>
<button type="button" class="vc-pill" data-part="add" disabled hidden>{add_note}</button>
<button type="button" class="vc-pill" data-part="analyze" title="{analyze_tip}" disabled>{analyze}</button>
</div></div>
<div data-part="activity" hidden></div>
<div data-part="report" hidden></div>
</div>
<div class="vc-card" data-part="list">
<div class="vc-filter"><span class="vc-search"></span><input class="vc-query" data-part="query" placeholder="{filter}" aria-label="{filter}" autocomplete="off" spellcheck="false"><button type="button" class="vc-clear" data-part="clear" aria-label="{clear}" hidden></button><span class="vc-summary" data-part="summary"></span></div>
<div class="vc-divider"></div>
<p class="vc-empty" data-part="empty" hidden></p>
<div data-part="rows"></div>
<p class="vc-foot">{foot}</p>
<svg class="vc-drop" aria-hidden="true"><rect></rect></svg>
</div>
</div>
<form id="vault-form" method="post" action="{action}" hidden><!--sid-form-token--></form>
<script type="application/json" id="vault-state">{state}</script>"#,
        action = "sid://settings/apply/vault",
        ok = t("OK"),
        import = t("Import"),
        add_note = t("Add note"),
        analyze_tip = t(ANALYZE),
        analyze = t("Analyze"),
        filter = t("Filter by name, memo or words"),
        clear = t("Clear the filter"),
        foot = t(
            "The agent never reads a private note: it asks you in the chat before it types one into a page. A locked file is attached only after you say yes there."
        ),
    )
}

/// What the page says under the vault's name.
fn detail(profile: Option<&str>) -> Text<'static> {
    let head = match profile {
        None => Text::Words("What the agent may draw on for you in this profile."),
        Some(name) => phrase(
            "What the agent may draw on for you in the \u{201C}{}\u{201D} profile.",
            &[&name],
        ),
    };
    let rest = t(
        "Every profile keeps a vault of its own, so what is kept here is never seen by the agent in another profile\u{2019}s windows. Paste text as a note, or import files and whole folders: a file keeps its folder and its name, so a form is handed \u{201C}Stanley Wang.pdf\u{201D}, not a renamed copy. The agent reads a note\u{2019}s words and each file\u{2019}s path and memo (one line on what the file is, which it chooses the file by). It never reads inside a file. Analyze writes the memos for you.",
    );
    Text::Data(format!("{} {rest}", head.plain()).into())
}
