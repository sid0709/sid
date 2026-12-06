//! Saving the page in front as one file with its images and styles (MHTML), as Chromium
//! serializes it, where the person chooses.

use std::time::Duration;

use engine_cef::PageRequest;
use gpui::{AppContext as _, Context, PromptLevel, Window};

use super::{BrowserWindow, page_interaction::PageInteraction};

impl BrowserWindow {
    pub(crate) fn save_page_archive(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_popup(window, cx);
        let Some(tab) = self.tabs.active().filter(|tab| {
            self.engine.has_page(tab.id) && browser_core::web_address(&tab.address).is_some()
        }) else {
            return;
        };
        let (id, address) = (tab.id, tab.address.clone());
        let name = format!("{}.mhtml", file_stem(tab.label()));
        let folder = self
            .profile
            .preferences
            .downloads
            .directory
            .clone()
            .or_else(dirs::download_dir)
            .or_else(dirs::home_dir)
            .unwrap_or_default();
        let chosen = cx.prompt_for_new_path(&folder, Some(&name));
        cx.spawn_in(window, async move |view, cx| {
            let Ok(Ok(Some(path))) = chosen.await else {
                return;
            };
            let page = PageInteraction {
                view: view.clone(),
                tab: id,
                address,
            };
            let archive = page
                .request(PageRequest::Archive, Duration::from_secs(30), cx)
                .await
                .and_then(|reply| {
                    reply["data"]
                        .as_str()
                        .map(str::to_owned)
                        .ok_or_else(|| "Chromium gave no copy of the page.".to_owned())
                });
            let saved = match archive {
                Ok(data) => {
                    let target = path.clone();
                    cx.background_spawn(async move {
                        std::fs::write(&target, data).map_err(|error| error.to_string())
                    })
                    .await
                }
                Err(error) => Err(error),
            };
            if let Err(error) = saved {
                let _ = view.update_in(cx, |_, window, cx| {
                    drop(window.prompt(
                        PromptLevel::Warning,
                        crate::locale::t("Could not save the page"),
                        Some(&error),
                        &[crate::locale::t("OK")],
                        cx,
                    ));
                });
            }
        })
        .detach();
    }
}

/// A file name from a page's title: no path separators or other characters file systems
/// refuse, at most 80 characters.
fn file_stem(title: &str) -> String {
    let stem: String = title
        .chars()
        .map(|letter| {
            if matches!(letter, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
                || letter.is_control()
            {
                ' '
            } else {
                letter
            }
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(80)
        .collect();
    if stem.trim_matches('.').is_empty() {
        "Page".into()
    } else {
        stem
    }
}

#[cfg(test)]
mod tests {
    use super::file_stem;

    #[test]
    fn a_title_makes_a_safe_file_name() {
        assert_eq!(file_stem("A/B: C?"), "A B C");
        assert_eq!(file_stem("  ..  "), "Page");
        assert_eq!(file_stem(&"x".repeat(200)).len(), 80);
    }
}
