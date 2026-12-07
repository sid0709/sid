use super::{controls::*, esc};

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
                    "Sync carries bookmarks, history, reading list and shortcuts. Settings stay on each computer.",
                    "Merge and sync",
                    &webdav_fields()
                ),
                transfer_form(
                    "export",
                    "Export an encrypted copy",
                    EXPORT_NOTES,
                    "Export…",
                    ""
                ),
                transfer_form(
                    "import",
                    "Import an encrypted copy",
                    "Merge adds what is missing and keeps every setting you changed here. Replace asks before it removes anything.",
                    "Import…",
                    &select(
                        "mode",
                        "What to do with this profile’s data",
                        &[
                            ("merge", "Merge with this profile"),
                            ("replace", "Replace this profile’s data"),
                        ],
                        "merge",
                    ),
                ),
            ),
            None,
        ),
    ))
}

/// What an exported copy holds and leaves out, and why, shown on the export form.
const EXPORT_NOTES: &str = "The copy holds bookmarks, history, reading list, start page shortcuts, this profile’s settings (search, start page, toolbar, downloads and each site’s choices) and your keyboard shortcuts.\n\
Cookies are not in it: Chromium keeps them encrypted with a key that stays on this computer, so they cannot be moved. You will sign in to websites again.\n\
Saved passwords, cards and addresses are not in it: export passwords from Autofill settings (it asks for Touch ID or your Mac password), and add cards and addresses again. The Vault is not in it either: its files can be larger than an archive holds.";

fn transfer_form(
    mode: &str,
    label: &'static str,
    notes: &'static str,
    button: &'static str,
    fields: &str,
) -> String {
    let action = action("profile-transfer", "profiles");
    let (label, button) = (esc(crate::locale::t(label)), esc(crate::locale::t(button)));
    let notes: String = notes
        .lines()
        .map(|line| {
            format!(
                r#"<span class="detail">{}</span>"#,
                esc(crate::locale::t(line))
            )
        })
        .collect();
    format!(
        r#"<form class="transfer-form" method="post" action="{action}"><!--sid-form-token-->{}<strong>{label}</strong>{notes}{fields}{}<button class="button" type="submit">{button}</button></form>"#,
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

fn secret(name: &str, label: &'static str, required: bool) -> String {
    let label = esc(crate::locale::t(label));
    let required = if required {
        r#"required minlength="12""#
    } else {
        ""
    };
    format!(
        r#"<input class="field" aria-label="{label}" name="{name}" type="password" placeholder="{label}" autocomplete="off" {required}>"#
    )
}

#[cfg(test)]
mod tests {
    use super::page;

    #[test]
    fn the_export_says_what_it_leaves_out_and_the_import_asks_merge_or_replace() {
        let html = page();
        // Cookies, with the reason, and the secrets and the Vault.
        assert!(html.contains("Cookies are not in it"));
        assert!(html.contains("a key that stays on this computer"));
        assert!(html.contains("Saved passwords, cards and addresses are not in it"));
        assert!(html.contains("The Vault is not in it either"));
        // What it does hold.
        assert!(html.contains("this profile’s settings"));
        assert!(html.contains("your keyboard shortcuts"));
        // Only the sync is told it leaves settings out; only the import has the choice.
        assert!(html.contains("Settings stay on each computer."));
        assert_eq!(html.matches(r#"<select name="mode""#).count(), 1);
        assert!(html.contains(r#"<option value="merge" selected>"#));
        assert!(html.contains(r#"value="replace""#));
    }
}
