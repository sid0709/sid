use super::controls::*;

pub(super) fn page() -> String {
    card(&row(
        "Sync",
        "Keep bookmarks, history, reading list and shortcuts on your devices in an encrypted archive.",
        &sheet(
            "Sync and transfer…",
            "Sync and transfer",
            "Use the same passphrase of at least 12 characters on each device.",
            &format!(
                r#"<div class="transfer-forms">{}{}{}</div>"#,
                transfer_form(
                    "sync",
                    "Sync with WebDAV",
                    "Merge and sync",
                    &webdav_fields()
                ),
                transfer_form("export", "Export an encrypted copy", "Export…", ""),
                transfer_form("import", "Import an encrypted copy", "Import…", ""),
            ),
            None,
        ),
    ))
}

fn transfer_form(mode: &str, label: &str, button: &str, fields: &str) -> String {
    let action = action("profile-transfer", "profiles");
    format!(
        r#"<form class="transfer-form" method="post" action="{action}"><!--sid-form-token-->{}<strong>{label}</strong>{fields}{}<button class="button" type="submit">{button}</button></form>"#,
        hidden("value", mode),
        secret("passphrase", "Archive passphrase", true),
    )
}

fn webdav_fields() -> String {
    input(
        "endpoint",
        "WebDAV archive address",
        "",
        "https://example.com/sid.profile",
    ) + &input("user", "WebDAV username", "", "Username (optional)")
        + &secret("password", "WebDAV password", false)
}

fn secret(name: &str, label: &str, required: bool) -> String {
    let required = if required {
        r#"required minlength="12""#
    } else {
        ""
    };
    format!(
        r#"<input class="field" aria-label="{label}" name="{name}" type="password" placeholder="{label}" autocomplete="off" {required}>"#
    )
}
