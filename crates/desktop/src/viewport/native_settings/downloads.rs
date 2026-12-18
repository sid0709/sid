//! Settings > Downloads in GPUI: where files go and what is done when they come. Its rows, words
//! and changes are the page's (`pages/settings/downloads.rs`).

use gpui::{AnyElement, Context, SharedString, prelude::*};

use super::{
    Look,
    parts::{button, card, row},
    wire::{button_row, set, switch_row},
};
use crate::{
    locale::t,
    pages::{PageSnapshot, settings_shared::folder_label},
    window::BrowserWindow,
};

pub(super) fn render(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    let downloads = &snap.preferences.downloads;
    let (tk, medium) = (look.tk, look.medium);
    let mut location = Vec::new();
    if downloads.directory.is_some() {
        location.push(
            button(
                tk,
                medium,
                "downloads-default-folder",
                t("Use Downloads"),
                set(cx, "download-directory", "default"),
            )
            .into_any_element(),
        );
    }
    location.push(
        button(
            tk,
            medium,
            "downloads-change-folder",
            t("Change…"),
            set(cx, "downloads-folder", "choose"),
        )
        .into_any_element(),
    );
    let mut rows = vec![
        row(
            tk,
            medium,
            t("Location"),
            Some(folder_label(downloads).into()),
            location,
        ),
        switch_row(
            look,
            cx,
            "download-prompt",
            (
                "Ask where to save each file before downloading",
                Some(t("Choose the destination when you download a file.").into()),
            ),
            downloads.prompt,
        ),
    ];
    if !downloads.auto_open_types.is_empty() {
        let types = downloads
            .auto_open_types
            .iter()
            .map(|extension| format!(".{extension}"))
            .collect::<Vec<_>>()
            .join(", ");
        rows.push(button_row(
            look,
            "downloads-auto-clear",
            (
                "Open certain file types automatically after downloading",
                Some(SharedString::from(types)),
            ),
            "Clear",
            set(cx, "download-auto-clear", "clear"),
        ));
    }
    rows.push(switch_row(
        look,
        cx,
        "download-completion",
        (
            "Show downloads when they’re done",
            Some(t("Open the Downloads page after a file finishes.").into()),
        ),
        downloads.show_on_completion,
    ));
    rows.push(button_row(
        look,
        "downloads-reveal",
        ("Open the folder", None),
        if cfg!(target_os = "macos") {
            "Show in Finder"
        } else {
            "Show in folder"
        },
        set(cx, "downloads-folder", "reveal"),
    ));
    vec![card(tk, rows).into_any_element()]
}
