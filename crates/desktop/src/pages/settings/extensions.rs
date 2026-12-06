use browser_core::RuntimeStyle;
use engine_cef::Extension;

use super::{
    PageSnapshot,
    controls::{card, data, group, row, submit, switch},
};
use crate::locale;

pub(super) fn page(extensions: &[Extension], snap: &PageSnapshot) -> String {
    if snap.guest {
        return card(&row("Extensions are available in regular profiles", "", ""));
    }
    let wanted = snap.runtime_style == RuntimeStyle::Chrome;
    let detail = match (wanted, engine_cef::chrome_style_active()) {
        (true, true) => {
            "Pages are made in Chrome's own style, which runs extensions. A change applies when Sid starts again."
        }
        (true, false) => {
            "Extensions are not running: this system cannot make pages of Chrome style, or Sid was started with SID_RUNTIME_STYLE=alloy."
        }
        (false, _) => "Extensions do not run while this is off. Turn it on and start Sid again.",
    };
    let runtime = card(&row(
        "Use Chrome runtime (needed for extensions)",
        detail,
        &switch(
            "runtime-style",
            "extensions",
            "Use Chrome runtime (needed for extensions)",
            wanted,
        ),
    ));
    let actions = [
        (
            "Chrome Web Store",
            "Find extensions and add them to Sid.",
            "store",
            "Open Store",
        ),
        (
            "Manage Extensions",
            "Turn extensions on or off, remove them and see their errors. Turn on Developer mode there to load an unpacked extension.",
            "manager",
            "Open Manager",
        ),
        (
            "Keyboard Shortcuts",
            "The keys of the extensions that have commands.",
            "shortcuts",
            "Open Shortcuts",
        ),
    ]
    .map(|(title, detail, target, label)| {
        row(
            title,
            detail,
            &submit("open-extensions", target, "extensions", label),
        )
    })
    .concat();
    let installed = if extensions.is_empty() {
        row(
            "No installed extensions",
            "Find extensions in the Chrome Web Store.",
            "",
        )
    } else {
        extensions.iter().map(extension_row).collect()
    };
    runtime + &card(&actions) + &group("Installed extensions", "", &installed)
}

/// One installed extension: what it is, whether it is on, what it may do, and its buttons.
fn extension_row(extension: &Extension) -> String {
    let mut facts = vec![
        locale::phrase("Version {}", &[&extension.version]),
        locale::t(if extension.enabled { "On" } else { "Off" }).to_owned(),
    ];
    if extension.pinned {
        facts.push(locale::t("Pinned to the toolbar").to_owned());
    }
    if extension.unpacked {
        facts.push(locale::t("Loaded from a folder").to_owned());
    }
    if extension.incognito {
        facts.push(locale::t("Allowed in private windows").to_owned());
    }
    let mut detail = facts.join(" · ");
    if !extension.description.is_empty() {
        detail = format!("{} — {detail}", extension.description);
    }
    let sites = if extension.all_sites {
        Some(locale::t("Can read and change every site").to_owned())
    } else if !extension.sites.is_empty() {
        Some(locale::phrase(
            "Can read and change {}",
            &[&extension.sites.join(", ")],
        ))
    } else {
        None
    };
    let abilities: Vec<String> = sites
        .into_iter()
        .chain(
            extension
                .permissions
                .iter()
                .map(|text| locale::message(text.clone())),
        )
        .collect();
    if !abilities.is_empty() {
        detail = format!("{detail}\n{}", abilities.join(" · "));
    }
    let pin = if extension.has_action && extension.enabled {
        let (value, label) = if extension.pinned {
            (format!("{}:off", extension.id), "Unpin")
        } else {
            (format!("{}:on", extension.id), "Pin to toolbar")
        };
        submit("pin-extension", &value, "extensions", label)
    } else {
        String::new()
    };
    let details = submit("open-extensions", &extension.id, "extensions", "Details");
    row(
        data(&extension.name),
        data(&detail),
        &format!("{pin}{details}"),
    )
}

#[cfg(test)]
mod tests {
    use browser_core::Profile;

    use super::*;

    fn snapshot(guest: bool) -> PageSnapshot {
        super::super::super::snapshot(&Profile::default(), false, "", "", guest, true)
    }

    fn vault() -> Extension {
        Extension {
            id: "nngceckbapebfimnlniiiahkandclblb".into(),
            name: "Vault".into(),
            version: "2026.11".into(),
            description: "Keeps your logins".into(),
            enabled: true,
            pinned: true,
            has_action: true,
            all_sites: true,
            permissions: vec!["Read and change your browsing history".into()],
            ..Extension::default()
        }
    }

    #[test]
    fn a_guest_window_says_extensions_are_for_regular_profiles() {
        let page = page(&[vault()], &snapshot(true));
        assert!(page.contains("Extensions are available in regular profiles"));
        assert!(!page.contains("Vault"));
    }

    #[test]
    fn the_page_lists_each_extension_with_what_it_may_do_and_its_buttons() {
        let page = page(&[vault()], &snapshot(false));
        assert!(page.contains("Use Chrome runtime (needed for extensions)"));
        assert!(page.contains("runtime-style"));
        assert!(page.contains("Vault"));
        assert!(page.contains("Version 2026.11"));
        assert!(page.contains("Pinned to the toolbar"));
        assert!(page.contains("Can read and change every site"));
        assert!(page.contains("Read and change your browsing history"));
        // Unpin, because it is pinned; and the details page of Chromium's own.
        assert!(page.contains("nngceckbapebfimnlniiiahkandclblb:off"));
        assert!(page.contains("open-extensions"));
        assert!(page.contains("Unpin"));
    }

    #[test]
    fn an_extension_without_a_button_cannot_be_pinned() {
        let mut quiet = vault();
        quiet.has_action = false;
        quiet.pinned = false;
        let page = page(&[quiet], &snapshot(false));
        assert!(!page.contains("pin-extension"));
        let mut off = vault();
        off.enabled = false;
        assert!(!super::extension_row(&off).contains("pin-extension"));
    }

    #[test]
    fn no_extensions_points_to_the_store() {
        let page = page(&[], &snapshot(false));
        assert!(page.contains("No installed extensions"));
        assert!(page.contains("Chrome Web Store"));
    }
}
