use browser_core::ProfileTransfer;
use gpui::{AppContext as _, Context, PathPromptOptions, Window};

use crate::{pages::Transfer, profile_transfer, window::BrowserWindow};

impl BrowserWindow {
    pub(super) fn transfer_profile(
        &self,
        action: Transfer,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let profile = ProfileTransfer::capture(&self.profile);
        let picker = match action {
            Transfer::Export(_) => {
                let dir = dirs::document_dir()
                    .or_else(dirs::home_dir)
                    .unwrap_or_else(std::env::temp_dir);
                let picker = cx.prompt_for_new_path(&dir, Some("Sid.profile"));
                Some(cx.spawn(async move |_, _| picker.await.ok()?.ok().flatten()))
            }
            Transfer::Import(_) => {
                let picker = cx.prompt_for_paths(PathPromptOptions {
                    files: true,
                    directories: false,
                    multiple: false,
                    prompt: Some("Open Sid profile archive".into()),
                });
                Some(cx.spawn(async move |_, _| picker.await.ok()?.ok().flatten()?.pop()))
            }
            Transfer::Sync(..) => None,
        };
        cx.spawn_in(window, async move |view, cx| {
            let file = match picker {
                Some(picker) => {
                    let Some(path) = picker.await else {
                        return;
                    };
                    Some(path)
                }
                None => None,
            };
            let result = cx
                .background_spawn(async move {
                    match (action, file) {
                        (Transfer::Export(passphrase), Some(path)) => {
                            profile_transfer::save(&path, &profile, &passphrase).map(|()| None)
                        }
                        (Transfer::Import(passphrase), Some(path)) => {
                            profile_transfer::load(&path, &passphrase).map(Some)
                        }
                        (Transfer::Sync(remote, passphrase), _) => {
                            profile_transfer::synchronize(remote, profile, &passphrase).map(Some)
                        }
                        _ => Err("Choose a profile archive.".into()),
                    }
                })
                .await;
            let _ = view.update_in(cx, |browser, _, cx| {
                match result {
                    Ok(Some(merged)) => {
                        merged.apply(&mut browser.profile);
                        browser.save_profile();
                        browser.publish_internal_pages(cx);
                        browser.internal_pages.status("Profile data merged.", false);
                    }
                    Ok(None) => browser
                        .internal_pages
                        .status("Encrypted profile copy saved.", false),
                    Err(error) => browser.internal_pages.status(error, true),
                }
                browser.refresh_settings_page();
            });
        })
        .detach();
    }
}
