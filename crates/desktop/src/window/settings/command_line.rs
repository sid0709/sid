use gpui::{AppContext as _, Context, PathPromptOptions, Window};

use crate::{app::command_line, window::BrowserWindow};

impl BrowserWindow {
    pub(super) fn install_user_command(&self, window: &mut Window, cx: &mut Context<Self>) {
        let pick = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(crate::locale::t("Choose a folder on your PATH").into()),
        });
        cx.spawn_in(window, async move |view, cx| {
            let Ok(Ok(Some(mut paths))) = pick.await else {
                return;
            };
            let Some(folder) = paths.pop() else {
                return;
            };
            let result = cx
                .background_spawn(async move { command_line::install(&folder) })
                .await;
            let _ = view.update_in(cx, |browser, _, _| {
                match result {
                    Ok(path) => browser
                        .internal_pages
                        .status(format!("Command installed at {}.", path.display()), false),
                    Err(error) => browser
                        .internal_pages
                        .status(format!("Could not install the command ({error})."), true),
                }
                browser.refresh_settings_page();
            });
        })
        .detach();
    }
}
