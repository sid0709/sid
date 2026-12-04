use engine_cef::ExtensionsPage;
use gpui::{Context, PromptLevel, Window};

use super::BrowserWindow;

impl BrowserWindow {
    pub(crate) fn open_extensions(
        &mut self,
        page: ExtensionsPage,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_popup(window, cx);
        let exclude = cx
            .global::<crate::app::RuntimeSettings>()
            .preferences()
            .exclude_from_capture;
        if let Err(error) = self.engine.open_extensions(page, exclude) {
            drop(window.prompt(
                PromptLevel::Warning,
                "Could not open Extensions",
                Some(&error.to_string()),
                &["OK"],
                cx,
            ));
        }
    }
}
