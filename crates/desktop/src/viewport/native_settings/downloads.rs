//! Settings > Downloads in GPUI: where files go and what is done when they come. Its rows, words
//! and changes are the page's (`pages/settings/downloads.rs`).

use browser_core::DownloadPreferences;
use gpui::{AnyElement, Context, SharedString, prelude::*};

use super::{
    Look,
    parts::{button, card, link_pill, row},
    wire::{button_row, set, switch_row},
};
use crate::{locale::t, pages::PageSnapshot, window::BrowserWindow};

pub(super) fn render(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    let downloads = &snap.preferences.downloads;
    let (tk, medium) = (look.tk, look.medium);
    // Where downloads go, as the canvas shows it: the folder at the end of the row, which opens
    // the chooser; the way back to the Downloads folder beside it once another is chosen.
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
        link_pill(
            tk,
            "downloads-change-folder",
            Some(folder_label(downloads).into()),
            set(cx, "downloads-folder", "choose"),
        )
        .into_any_element(),
    );
    let mut rows = vec![
        row(tk, medium, t("Location"), None, location),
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

/// Where downloads go, as a person reads it: under the home folder as `~/…`.
fn folder_label(downloads: &DownloadPreferences) -> String {
    let directory = downloads.directory.clone().or_else(dirs::download_dir);
    directory.map_or_else(
        || "System default".into(),
        |path| {
            if let Some(home) = dirs::home_dir()
                && let Ok(relative) = path.strip_prefix(home)
                && !relative.as_os_str().is_empty()
                && cfg!(unix)
            {
                return format!("~/{}", relative.display());
            }
            path.display().to_string()
        },
    )
}
