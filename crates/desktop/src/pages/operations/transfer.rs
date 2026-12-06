use browser_core::ImportMode;
use zeroize::Zeroizing;

use crate::profile_transfer::Remote;

use super::Field;

pub(crate) enum Transfer {
    Export(Zeroizing<String>),
    /// An archive to bring in, and whether it is merged into the profile or replaces its data.
    Import(Zeroizing<String>, ImportMode),
    Sync(Remote, Zeroizing<String>),
}

pub(super) fn action(mode: &str, field: Field<'_>) -> Option<Transfer> {
    let passphrase = field("passphrase");
    if passphrase.chars().count() < 12 || passphrase.len() > 1024 {
        return None;
    }
    let passphrase = Zeroizing::new(passphrase.into());
    match mode {
        "export" => Some(Transfer::Export(passphrase)),
        // Merging adds and keeps, so it is what a form that does not say gets. Replacing is
        // asked for by name, and confirmed once the archive is open.
        "import" => Some(Transfer::Import(
            passphrase,
            match field("mode") {
                "" => ImportMode::Merge,
                key => ImportMode::from_key(key)?,
            },
        )),
        "sync" => Some(Transfer::Sync(
            Remote::new(field("endpoint"), field("user"), field("password"))?,
            passphrase,
        )),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn import(mode: &'static str) -> Option<Transfer> {
        action("import", &move |name: &str| match name {
            "passphrase" => "a passphrase long enough",
            "mode" => mode,
            _ => "",
        })
    }

    #[test]
    fn an_import_merges_unless_it_is_asked_to_replace() {
        for (mode, expected) in [
            ("", ImportMode::Merge),
            ("merge", ImportMode::Merge),
            ("replace", ImportMode::Replace),
        ] {
            assert!(matches!(
                import(mode),
                Some(Transfer::Import(_, chosen)) if chosen == expected
            ));
        }
        assert!(import("overwrite").is_none());
    }

    #[test]
    fn a_short_passphrase_opens_and_seals_nothing() {
        let short = |name: &str| {
            if name == "passphrase" {
                "too short"
            } else {
                ""
            }
        };
        assert!(action("import", &short).is_none());
        assert!(action("export", &short).is_none());
    }
}
