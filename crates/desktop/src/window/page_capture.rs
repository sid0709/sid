//! Capturing the page in front as a PNG in the downloads folder: what shows, or the whole
//! page. Chromium draws it; nothing leaves this computer.

use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use base64::Engine as _;
use engine_cef::PageRequest;
use gpui::{AppContext as _, Context, PromptLevel, Window};

use super::{BrowserWindow, page_interaction::PageInteraction};

/// The tallest full-page capture, in CSS pixels: Chromium's own surface limit.
const TALLEST: f64 = 16_384.;

impl BrowserWindow {
    pub(crate) fn capture_page(&mut self, full: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.close_popup(window, cx);
        let Some(tab) = self
            .tabs
            .active()
            .filter(|tab| self.engine.has_page(tab.id))
        else {
            return;
        };
        let (id, address) = (tab.id, tab.address.clone());
        let folder = self
            .profile
            .preferences
            .downloads
            .directory
            .clone()
            .or_else(dirs::download_dir);
        let name = file_name(crate::window::local_now());
        cx.spawn_in(window, async move |view, cx| {
            let page = PageInteraction {
                view: view.clone(),
                tab: id,
                address,
            };
            let clip = if full {
                page.request(PageRequest::LayoutMetrics, Duration::from_secs(4), cx)
                    .await
                    .ok()
                    .and_then(|metrics| {
                        let size = &metrics["cssContentSize"];
                        Some((
                            size["width"].as_f64()?,
                            size["height"].as_f64()?.min(TALLEST),
                        ))
                    })
            } else {
                None
            };
            let picture = page
                .request(PageRequest::Capture(clip), Duration::from_secs(10), cx)
                .await
                .and_then(|reply| {
                    let data = reply["data"]
                        .as_str()
                        .ok_or(crate::locale::t("Chromium drew no picture."))?;
                    base64::engine::general_purpose::STANDARD
                        .decode(data)
                        .map_err(|error| error.to_string())
                });
            let saved = match (picture, folder) {
                (Ok(bytes), Some(folder)) => {
                    cx.background_spawn(async move { save(&folder, &name, &bytes) })
                        .await
                }
                (Ok(_), None) => Err(crate::locale::t(
                    "There is no downloads folder to keep the picture in.",
                )
                .into()),
                (Err(error), _) => Err(error),
            };
            let _ = view.update_in(cx, |_, window, cx| {
                let (title, detail, buttons): (&str, String, &[&str]) = match &saved {
                    Ok(path) => (
                        crate::locale::t("Page captured"),
                        path.display().to_string(),
                        &[crate::locale::t("OK"), reveal_label()],
                    ),
                    Err(error) => (
                        crate::locale::t("Could not capture the page"),
                        error.clone(),
                        &[crate::locale::t("OK")],
                    ),
                };
                let answer = window.prompt(PromptLevel::Info, title, Some(&detail), buttons, cx);
                cx.spawn(async move |_, cx| {
                    if let Ok(path) = saved
                        && answer.await.is_ok_and(|choice| choice == 1)
                    {
                        let _ = cx.update(|cx| cx.reveal_path(&path));
                    }
                })
                .detach();
            });
        })
        .detach();
    }
}

fn reveal_label() -> &'static str {
    if cfg!(target_os = "macos") {
        crate::locale::t("Show in Finder")
    } else {
        crate::locale::t("Show in Folder")
    }
}

/// `Sid capture 2026-12-04 at 21.05.09.png`, as the Mac names screenshots.
fn file_name(now: time::OffsetDateTime) -> String {
    format!(
        "Sid capture {:04}-{:02}-{:02} at {:02}.{:02}.{:02}",
        now.year(),
        u8::from(now.month()),
        now.day(),
        now.hour(),
        now.minute(),
        now.second()
    )
}

/// Writes the picture under a name no file in `folder` has.
fn save(folder: &Path, name: &str, bytes: &[u8]) -> Result<PathBuf, String> {
    let mut path = folder.join(format!("{name}.png"));
    let mut count = 1;
    while path.exists() {
        count += 1;
        path = folder.join(format!("{name} ({count}).png"));
    }
    std::fs::write(&path, bytes)
        .map(|()| path)
        .map_err(|error| format!("The picture could not be saved: {error}"))
}

#[cfg(test)]
mod tests {
    use super::{file_name, save};

    #[test]
    fn a_capture_gets_a_dated_name_that_is_free() {
        let moment = time::OffsetDateTime::from_unix_timestamp(1_796_418_309).unwrap();
        assert_eq!(file_name(moment), "Sid capture 2026-12-04 at 21.05.09");
        let folder = tempfile::tempdir().unwrap();
        let first = save(folder.path(), "shot", b"png").unwrap();
        let second = save(folder.path(), "shot", b"png").unwrap();
        assert_eq!(first.file_name().unwrap(), "shot.png");
        assert_eq!(second.file_name().unwrap(), "shot (2).png");
    }
}
