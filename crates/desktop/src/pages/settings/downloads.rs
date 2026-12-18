use browser_core::DownloadPreferences;

use super::{PageSnapshot, controls::*};

/// Where downloads go, as a person reads it: under the home folder as `~/…`.
pub(crate) fn folder_label(downloads: &DownloadPreferences) -> String {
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

pub(super) fn page(snap: &PageSnapshot) -> String {
    let downloads = &snap.preferences.downloads;
    let directory = folder_label(downloads);
    let change = submit("downloads-folder", "choose", "downloads", "Change…");
    let reset = if downloads.directory.is_some() {
        submit(
            "download-directory",
            "default",
            "downloads",
            "Use Downloads",
        )
    } else {
        String::new()
    };
    let reveal = if cfg!(target_os = "macos") {
        "Show in Finder"
    } else {
        "Show in folder"
    };
    card(
        &[
            row(
                "Location",
                &directory,
                &format!(r#"<div class="form-controls">{reset}{change}</div>"#),
            ),
            row(
                "Ask where to save each file before downloading",
                "Choose the destination when you download a file.",
                &switch(
                    "download-prompt",
                    "downloads",
                    "Ask where to save each file",
                    downloads.prompt,
                ),
            ),
            auto_open(downloads),
            row(
                "Show downloads when they’re done",
                "Open the Downloads page after a file finishes.",
                &switch(
                    "download-completion",
                    "downloads",
                    "Show downloads when they’re done",
                    downloads.show_on_completion,
                ),
            ),
            row(
                "Open the folder",
                "",
                &submit("downloads-folder", "reveal", "downloads", reveal),
            ),
        ]
        .concat(),
    )
}

fn auto_open(downloads: &DownloadPreferences) -> String {
    if downloads.auto_open_types.is_empty() {
        return String::new();
    }
    let active = downloads
        .auto_open_types
        .iter()
        .map(|extension| format!(".{extension}"))
        .collect::<Vec<_>>()
        .join(", ");
    row(
        "Open certain file types automatically after downloading",
        &active,
        &submit("download-auto-clear", "clear", "downloads", "Clear"),
    )
}
