//! Settings > Extensions in GPUI: the Chrome runtime that runs them, the store, the manager and
//! the extensions' shortcuts, and each installed extension with what it may do, to pin to the
//! toolbar and to see in detail. Its rows, words and changes are the page's
//! (`pages/settings/extensions.rs`).

use browser_core::RuntimeStyle;
use engine_cef::Extension;
use gpui::{AnyElement, Context, SharedString, prelude::*};

use super::{
    Look,
    parts::{button, card, group, row},
    wire::{button_row, set, switch_row},
};
use crate::{
    locale::{message, phrase, t},
    pages::PageSnapshot,
    window::BrowserWindow,
};

pub(super) fn render(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    let (tk, medium) = (look.tk, look.medium);
    if snap.guest {
        return vec![
            card(
                tk,
                vec![row(
                    tk,
                    medium,
                    t("Extensions are available in regular profiles"),
                    None,
                    Vec::new(),
                )],
            )
            .into_any_element(),
        ];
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
    let runtime = switch_row(
        look,
        cx,
        "runtime-style",
        (
            "Use Chrome runtime (needed for extensions)",
            Some(t(detail).into()),
        ),
        wanted,
    );
    let actions = [
        ("Chrome Web Store", "Find extensions and add them to Sid.", ("extensions-store", "store"), "Open Store"),
        (
            "Manage Extensions",
            "Turn extensions on or off, remove them and see their errors. Turn on Developer mode there to load an unpacked extension.",
            ("extensions-manager", "manager"),
            "Open Manager",
        ),
        (
            "Keyboard Shortcuts",
            "The keys of the extensions that have commands.",
            ("extensions-shortcuts", "shortcuts"),
            "Open Shortcuts",
        ),
    ]
    .map(|(title, detail, (id, target), label)| {
        button_row(look, id, (title, Some(t(detail).into())), label, set(cx, "open-extensions", target))
    });
    let installed = look.browser.extension_bar.all();
    let rows = if installed.is_empty() {
        vec![row(
            tk,
            medium,
            t("No installed extensions"),
            Some(t("Find extensions in the Chrome Web Store.").into()),
            Vec::new(),
        )]
    } else {
        installed
            .iter()
            .enumerate()
            .map(|(index, extension)| extension_row(index, extension, look, cx))
            .collect()
    };
    vec![
        card(tk, vec![runtime]).into_any_element(),
        card(tk, actions.into_iter().collect()).into_any_element(),
        group(tk, t("Installed extensions"), "", card(tk, rows)).into_any_element(),
    ]
}

/// An extension: its name, what it is and what it may do, Pin or Unpin, and Details.
fn extension_row(
    index: usize,
    extension: &Extension,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> AnyElement {
    let (tk, medium) = (look.tk, look.medium);
    let mut facts = vec![
        phrase("Version {}", &[&extension.version]),
        t(if extension.enabled { "On" } else { "Off" }).to_owned(),
    ];
    if extension.pinned {
        facts.push(t("Pinned to the toolbar").to_owned());
    }
    if extension.unpacked {
        facts.push(t("Loaded from a folder").to_owned());
    }
    if extension.incognito {
        facts.push(t("Allowed in private windows").to_owned());
    }
    let mut detail = facts.join(" · ");
    if !extension.description.is_empty() {
        detail = format!("{} — {detail}", extension.description);
    }
    let sites = if extension.all_sites {
        Some(t("Can read and change every site").to_owned())
    } else if !extension.sites.is_empty() {
        Some(phrase(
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
                .map(|text| message(text.clone())),
        )
        .collect();
    if !abilities.is_empty() {
        detail = format!("{detail}\n{}", abilities.join(" · "));
    }
    let mut controls = Vec::new();
    if extension.has_action && extension.enabled {
        let (value, label) = if extension.pinned {
            (format!("{}:off", extension.id), "Unpin")
        } else {
            (format!("{}:on", extension.id), "Pin to toolbar")
        };
        controls.push(
            button(
                tk,
                medium,
                ("pin-extension", index),
                t(label),
                set(cx, "pin-extension", value),
            )
            .into_any_element(),
        );
    }
    controls.push(
        button(
            tk,
            medium,
            ("extension-details", index),
            t("Details"),
            set(cx, "open-extensions", extension.id.clone()),
        )
        .into_any_element(),
    );
    row(
        tk,
        medium,
        SharedString::from(extension.name.clone()),
        Some(detail.into()),
        controls,
    )
}
