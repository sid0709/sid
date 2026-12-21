use super::*;

impl BrowserWindow {
    pub(super) fn finish_clearing(
        &self,
        clearing: Vec<std::sync::mpsc::Receiver<PageReply>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let work = cx.background_spawn(async move {
            clearing
                .into_iter()
                .map(|request| {
                    request
                        .recv_timeout(Duration::from_secs(5))
                        .map_err(|_| "Chromium did not finish clearing the selected data.".into())
                        .and_then(|result| result)
                })
                .find_map(Result::err)
        });
        cx.spawn_in(window, async move |view, cx| {
            let error = work.await;
            let _ = view.update_in(cx, |browser, _, _| {
                if let Some(error) = error {
                    browser.internal_pages.status(error, true);
                } else {
                    browser
                        .internal_pages
                        .status("Selected browser data cleared.", false);
                }
                browser.refresh_settings_page();
            });
        })
        .detach();
    }

    /// Asks where to save the profile's bookmarks as an HTML file, and saves them there.
    pub(super) fn export_bookmarks(&mut self, cx: &mut gpui::Context<Self>) {
        let html = browser_core::bookmarks_html(&self.profile.bookmarks);
        let folder = dirs::download_dir()
            .or_else(dirs::home_dir)
            .unwrap_or_else(|| PathBuf::from("."));
        let chosen = cx.prompt_for_new_path(&folder, Some("Sid bookmarks.html"));
        cx.spawn(async move |view, cx| {
            let Ok(Ok(Some(path))) = chosen.await else {
                return;
            };
            let saved = std::fs::write(&path, html);
            let _ = view.update(cx, |browser, _| {
                match saved {
                    Ok(()) => browser
                        .internal_pages
                        .status(format!("Bookmarks exported to {}.", path.display()), false),
                    Err(error) => browser.internal_pages.status(
                        format!("The bookmarks could not be exported: {error}"),
                        true,
                    ),
                }
                browser.refresh_settings_page();
            });
        })
        .detach();
    }

    /// Carries out a button of Settings > Command Line about other programs using Sid.
    pub(super) fn run_control_action(
        &mut self,
        action: crate::pages::ControlAction,
        cx: &mut gpui::Context<Self>,
    ) {
        #[cfg(unix)]
        {
            use crate::{app::control::ControlHub, pages::ControlAction};
            let result = match action {
                ControlAction::Enable(enabled) => {
                    cx.global_mut::<ControlHub>().set_enabled(enabled)
                }
                ControlAction::Agent(on) => cx.global_mut::<ControlHub>().set_agent(on),
                ControlAction::Revoke(path) => cx.global_mut::<ControlHub>().revoke(&path),
                ControlAction::Stop => {
                    cx.global_mut::<ControlHub>().stop_all();
                    Ok(())
                }
                ControlAction::CopyMcp => {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                        crate::control::cli::mcp_config(),
                    ));
                    self.internal_pages
                        .status("The MCP entry is on the clipboard.", false);
                    Ok(())
                }
            };
            if let Err(error) = result {
                self.internal_pages.status(error, true);
            }
            cx.refresh_windows();
        }
        #[cfg(not(unix))]
        {
            let _ = action;
            self.internal_pages
                .status("Other programs cannot use Sid on this platform yet.", true);
        }
        self.publish_internal_pages(cx);
        self.refresh_settings_page();
    }
}
