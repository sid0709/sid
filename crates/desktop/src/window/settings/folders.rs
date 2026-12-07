use std::path::PathBuf;

use gpui::{Context, PathPromptOptions, Window};

use super::BrowserWindow;

impl BrowserWindow {
    pub(super) fn choose_downloads(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let chooser = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(crate::locale::t("Choose download folder").into()),
        });
        cx.spawn_in(window, async move |view, cx| {
            let Ok(Ok(Some(mut paths))) = chooser.await else {
                return;
            };
            let Some(path) = paths.pop() else {
                return;
            };
            let _ = view.update_in(cx, |browser, _, cx| {
                if path.to_str().is_some() {
                    browser.profile.preferences.downloads.directory = Some(path);
                    browser
                        .engine
                        .set_download_preferences(&browser.profile.preferences.downloads);
                    browser.save_profile();
                    browser.publish_internal_pages(cx);
                } else {
                    browser
                        .internal_pages
                        .status("Choose a folder with a Unicode path.", true);
                }
                browser.refresh_settings_page();
            });
        })
        .detach();
    }

    pub(super) fn reveal_settings_directory(
        &self,
        directory: Option<PathBuf>,
        cx: &mut Context<Self>,
    ) {
        if let Some(path) = directory.filter(|path| path.is_dir()) {
            cx.reveal_path(&path);
        } else {
            self.internal_pages
                .status("This folder is unavailable.", true);
            self.refresh_settings_page();
        }
    }
}
