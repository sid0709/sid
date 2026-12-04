use super::{PageSnapshot, controls::*};

pub(super) fn page(snap: &PageSnapshot) -> String {
    if snap.guest {
        return String::new();
    }
    let secret = |name, label| {
        format!(
            r#"<input class="field" aria-label="{label}" name="{name}" type="password" placeholder="{label}" autocomplete="off">"#
        )
    };
    let passphrase = secret("passphrase", "Archive passphrase");
    let mode = |value| hidden("value", value);
    let export = row(
        "Export an encrypted copy",
        "Use a passphrase of at least 12 characters.",
        &form(
            "profile-transfer",
            "profiles",
            &(mode("export") + &passphrase),
            "Export…",
        ),
    );
    let import = row(
        "Import an encrypted copy",
        "Merge the file’s data into this profile.",
        &form(
            "profile-transfer",
            "profiles",
            &(mode("import") + &passphrase),
            "Import…",
        ),
    );
    let fields = mode("sync")
        + &input(
            "endpoint",
            "WebDAV archive address",
            "",
            "https://example.com/sid.profile",
        )
        + &input("user", "WebDAV username", "", "Username (optional)")
        + &secret("password", "WebDAV password")
        + &passphrase;
    let sync = row(
        "Sync with WebDAV",
        "Use the same HTTPS archive address and passphrase on each device. Sync adds entries from both sides.",
        &form("profile-transfer", "profiles", &fields, "Merge and sync"),
    );
    group(
        "Profile transfer and sync",
        "Move bookmarks, history, reading list, and shortcuts. Each device keeps its own passwords, accounts, and settings.",
        &(export + &import + &sync),
    )
}
