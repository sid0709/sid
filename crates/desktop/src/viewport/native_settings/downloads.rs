//! Settings > Downloads in GPUI: where files go and what is done when they come. Its rows, words
//! and changes are the page's (`pages/settings/downloads.rs`): a change goes through Settings' own
//! (`BrowserWindow::change_setting`), as the page's forms did.

use browser_core::DownloadPreferences;
use design_tokens::Tokens;
use gpui::{AnyElement, ClickEvent, Context, FontWeight, SharedString, prelude::*};

use super::parts::{button, card, row, switch};
use crate::{locale::t, pages::settings_shared::folder_label, window::BrowserWindow};

/// What a switch asks for: the other of what it is.
fn turned(on: bool) -> &'static str {
    if on { "off" } else { "on" }
}

pub(super) fn render(
    downloads: &DownloadPreferences,
    tk: Tokens,
    medium: FontWeight,
    cx: &Context<BrowserWindow>,
) -> AnyElement {
    let change = |key: &'static str, value: &'static str| {
        cx.listener(
            move |view: &mut BrowserWindow, _: &ClickEvent, window, cx| {
                view.change_setting(key, value, window, cx);
            },
        )
    };
    let mut location = Vec::new();
    if downloads.directory.is_some() {
        location.push(
            button(
                tk,
                medium,
                "downloads-default-folder",
                t("Use Downloads"),
                change("download-directory", "default"),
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
            change("downloads-folder", "choose"),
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
        row(
            tk,
            medium,
            t("Ask where to save each file before downloading"),
            Some(t("Choose the destination when you download a file.").into()),
            vec![
                switch(
                    tk,
                    "downloads-prompt",
                    downloads.prompt,
                    change("download-prompt", turned(downloads.prompt)),
                )
                .into_any_element(),
            ],
        ),
    ];
    if !downloads.auto_open_types.is_empty() {
        let types = downloads
            .auto_open_types
            .iter()
            .map(|extension| format!(".{extension}"))
            .collect::<Vec<_>>()
            .join(", ");
        rows.push(row(
            tk,
            medium,
            t("Open certain file types automatically after downloading"),
            Some(SharedString::from(types)),
            vec![
                button(
                    tk,
                    medium,
                    "downloads-auto-clear",
                    t("Clear"),
                    change("download-auto-clear", "clear"),
                )
                .into_any_element(),
            ],
        ));
    }
    let reveal = if cfg!(target_os = "macos") {
        t("Show in Finder")
    } else {
        t("Show in folder")
    };
    rows.push(row(
        tk,
        medium,
        t("Show downloads when they’re done"),
        Some(t("Open the Downloads page after a file finishes.").into()),
        vec![
            switch(
                tk,
                "downloads-completion",
                downloads.show_on_completion,
                change("download-completion", turned(downloads.show_on_completion)),
            )
            .into_any_element(),
        ],
    ));
    rows.push(row(
        tk,
        medium,
        t("Open the folder"),
        None,
        vec![
            button(
                tk,
                medium,
                "downloads-reveal",
                reveal,
                change("downloads-folder", "reveal"),
            )
            .into_any_element(),
        ],
    ));
    card(tk, rows).into_any_element()
}
