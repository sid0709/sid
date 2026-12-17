//! Settings > Key Vault (docs/diary-memory-keys.md §6): the person's keys, which the agent uses without ever reading
//! them. Each key is a tool of the agent's, typed into a page only on its sites and asked about as the person chooses;
//! its values are in the system's credential store and are never shown here. The page reads the Key Vault's file as
//! it is drawn, and its forms change it before the page comes back (`operations/keys.rs`).

use sid_harness::keys::{self, KeyAsk, KeyEntry, KeyKind};

use super::{PageSnapshot, controls::*, esc};
use crate::locale::t;

const BACK: &str = "keys";

const KINDS: [(&str, &str); 4] = [
    ("card", "Payment card"),
    ("token", "API key"),
    ("number", "Identity or account number"),
    ("text", "Other secret"),
];

const ASKS: [(&str, &str); 4] = [
    ("", "As its kind does"),
    ("every_time", "Ask me each time"),
    ("once_per_task", "Ask me once a task"),
    ("never", "Don't ask on its sites"),
];

pub(super) fn page(snap: &PageSnapshot) -> String {
    let Some(folder) = snap.folder.as_ref().filter(|_| !snap.guest) else {
        return card(&row("Key Vault", "The Key Vault belongs to regular profiles.", ""));
    };
    let kept = keys::load(folder);
    let mut out = group(
        "Key Vault",
        "Values Sid uses for you without ever reading them: each key is a tool of the agent's, typed into a page only on the sites you name, and asked about as you choose. The values stay in this computer's keychain and are never shown here.",
        &add_row(),
    );
    let rows: String = kept.entries.iter().map(key_row).collect();
    if !rows.is_empty() {
        out.push_str(&group("Keys", "", &rows));
    }
    out
}

/// A password box of a form, which the page never fills.
fn secret_input(name: &str, label: &'static str) -> String {
    format!(
        r#"<input class="field" type="password" name="{}" aria-label="{}" placeholder="{}" autocomplete="off" maxlength="200">"#,
        esc(name),
        esc(t(label)),
        esc(t(label)),
    )
}

/// The form of a new key: its name, kind, sites and asking, and the values its kind takes.
fn add_row() -> String {
    let fields = input("label", "Name", "", "Personal Visa")
        + &select("kind", "Kind", &KINDS, "card")
        + &input("sites", "Sites", "", "shop.example, pay.example")
        + &select("ask", "When to ask", &ASKS, "")
        + &secret_input("value", "Value (an API key, a number or a text)")
        + &secret_input("number", "Card number")
        + &secret_input("expiry", "Expiry (MM/YY)")
        + &secret_input("cvc", "Security code")
        + &input("holder", "Name on the card", "", "Name on the card");
    let form = format!(
        r#"<form class="annotation-edit" method="post" action="{}"><!--sid-form-token-->{fields}<div class="sheet-actions">{}<button class="button primary">{}</button></div></form>"#,
        esc(&action("key-add", BACK)),
        cancel_button(),
        esc(t("Add")),
    );
    row(
        "Add a key",
        "A card's number, expiry, code and name, or one value for any other kind. Fill in the values its kind takes.",
        &sheet("Add", "Add a key", "", &form, None),
    )
}

/// What a key is, where it is used, and when it is asked about.
fn key_detail(entry: &KeyEntry) -> String {
    let kind = match entry.kind {
        KeyKind::Card => t("Payment card"),
        KeyKind::Token => t("API key"),
        KeyKind::Number => t("Identity or account number"),
        KeyKind::Text => t("Other secret"),
    };
    let sites = if entry.sites.is_empty() {
        t("Any https page").to_owned()
    } else {
        phrase("On {}", &[&entry.sites.join(", ")]).plain().to_owned()
    };
    let ask = match entry.asks() {
        KeyAsk::EveryTime => t("Asked each time"),
        KeyAsk::OncePerTask => t("Asked once a task"),
        KeyAsk::Never => t("Not asked on its sites"),
    };
    let mut parts = vec![kind.to_owned(), sites, ask.to_owned()];
    if entry.uses > 0 {
        parts.push(phrase("Used {} times", &[&entry.uses]).plain().to_owned());
    }
    parts.join(" · ")
}

fn key_row(entry: &KeyEntry) -> String {
    let name = &entry.name;
    let fields = hidden("name", name)
        + &input("sites", "Sites", &entry.sites.join(", "), "shop.example, pay.example")
        + &select("ask", "When to ask", &ASKS[1..], entry.ask.name());
    let edit_form = format!(
        r#"<form class="annotation-edit" method="post" action="{}"><!--sid-form-token-->{fields}<div class="sheet-actions">{}<button class="button primary">{}</button></div></form>"#,
        esc(&action("key-use", BACK)),
        cancel_button(),
        esc(t("Save")),
    );
    let edit = sheet(
        "Edit",
        "Where the key is used",
        "With no site named, the key may be used on any https page, and you are asked each time.",
        &edit_form,
        None,
    );
    let delete = confirm(
        "key-delete",
        name,
        BACK,
        "Delete",
        "Delete this key and its values?",
    );
    format!(
        r#"<div class="row"><div class="texts"><strong>{}</strong><span class="detail">{}</span></div><div class="form-controls">{edit}{delete}</div></div>"#,
        esc(&entry.label),
        esc(&key_detail(entry)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_drawn_with_where_it_is_used_and_never_with_a_value() {
        let folder = tempfile::tempdir().unwrap();
        let card = KeyEntry {
            name: "personal_visa".into(),
            label: "Personal <Visa>".into(),
            kind: KeyKind::Card,
            parts: KeyKind::Card.parts().iter().map(|part| part.to_string()).collect(),
            sites: vec!["shop.example".into()],
            uses: 2,
            ..KeyEntry::default()
        };
        std::fs::write(
            keys::path(folder.path()),
            serde_json::to_string(&keys::Keys { entries: vec![card] }).unwrap(),
        )
        .unwrap();
        let mut snap = crate::pages::snapshot(&browser_core::Profile::default(), false, "", "", false, true);
        snap.folder = Some(folder.path().to_path_buf());
        let html = page(&snap);
        assert!(html.contains("Personal &lt;Visa&gt;"), "{html}");
        assert!(html.contains("Payment card · On shop.example · Asked each time · Used 2 times"), "{html}");
        assert!(html.contains(r#"type="password" name="number""#) && html.contains("key-add"));
        assert!(html.contains(r#"value="personal_visa""#), "each key can be deleted");
        snap.guest = true;
        assert!(page(&snap).contains("belongs to regular profiles"));
    }
}
