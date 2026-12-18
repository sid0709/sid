//! The toolbar's extension area: the pinned buttons, the menu of every extension, and the
//! pages for managing them. Chromium's own extension system does the work (`docs/chrome-runtime.md`);
//! this is how Sid shows it.

pub(crate) mod access;
mod actions;
mod all_tabs;
mod bar;
mod button;
mod requests;

pub(crate) use bar::ExtensionBar;
pub(crate) use button::button;

use engine_cef::ExtensionsPage;
use gpui::{Context, PromptLevel, Window};

use super::BrowserWindow;

impl BrowserWindow {
    /// Reads the profile's extensions again for the toolbar when the list is old, or at once when
    /// `force`d. True when the toolbar has something new to draw.
    pub(crate) fn refresh_extensions(&mut self, force: bool) -> bool {
        if self.kind.is_private() || !engine_cef::chrome_style_active() {
            return self.extension_bar.set(Vec::new());
        }
        if !force && !self.extension_bar.due() {
            return false;
        }
        let changed = self.extension_bar.set(self.engine.installed_extensions());
        if changed {
            self.extension_bar.load_icons();
        }
        changed
    }

    pub(crate) fn open_extensions(
        &mut self,
        page: ExtensionsPage,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_popup(window, cx);
        engine_cef::diagnostic(
            "extensions",
            &format!(
                "open {}: private window {}, pages of Chrome style {}",
                page.address().unwrap_or_default(),
                self.kind.is_private(),
                engine_cef::chrome_style_active()
            ),
        );
        // With pages of Chrome style, Chromium's own pages are tabs, as they are in Chrome.
        if !self.kind.is_private()
            && engine_cef::chrome_style_active()
            && self.open_extensions_tab(&page, window, cx)
        {
            return;
        }
        engine_cef::diagnostic(
            "extensions",
            "not opened as a tab: Chromium's window is tried",
        );
        let exclude = cx
            .global::<crate::app::RuntimeSettings>()
            .preferences()
            .exclude_from_capture;
        if let Err(error) = self.engine.open_extensions(page, exclude) {
            drop(window.prompt(
                PromptLevel::Warning,
                crate::locale::t("Could not open Extensions"),
                Some(&error.to_string()),
                &[crate::locale::t("OK")],
                cx,
            ));
        }
    }

    /// Shows the extension page in a tab: one that already shows Chromium's extensions goes to
    /// it, any other opens a tab of its own. False when Chromium would not.
    fn open_extensions_tab(
        &mut self,
        page: &ExtensionsPage,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Ok(address) = page.address() else {
            return false;
        };
        if !page.is_chromium_page() {
            self.tabs.open(address);
            self.selection_changed(window, cx);
            return true;
        }
        let existing = self
            .tabs
            .iter()
            .find(|tab| tab.address.starts_with("chrome://extensions"))
            .map(|tab| tab.id);
        let id = existing.unwrap_or_else(|| self.tabs.open(address));
        if let Err(error) = self.engine.open_extensions_in_tab(id, page) {
            engine_cef::diagnostic("extensions", &format!("the tab could not be made: {error}"));
            if existing.is_none() {
                self.tabs.close(id);
            }
            return false;
        }
        engine_cef::diagnostic(
            "extensions",
            if existing.is_some() {
                "an extensions tab is shown again"
            } else {
                "an extensions tab is made"
            },
        );
        self.tabs.activate(id);
        self.selection_changed(window, cx);
        true
    }
}
