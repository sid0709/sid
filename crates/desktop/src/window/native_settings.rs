//! Settings drawn in GPUI (`viewport::native_settings`) in a window: which section the window draws
//! over the page of Settings, the changes it makes, and going to another section.

use browser_core::NavigationCommand;
use gpui::{Context, Window};

use super::BrowserWindow;
use crate::viewport::native_settings::{Section, first_match};

impl BrowserWindow {
    /// The section of Settings the window draws over the page in front, when it draws that one: not
    /// in a split view, whose two pages stay as they are.
    pub(crate) fn native_settings(&self) -> Option<Section> {
        if self.tabs.active_split().is_some() {
            return None;
        }
        self.tabs.active().and_then(|tab| Section::of(&tab.address))
    }

    /// Whether the window draws what is in place of the page in front: the start page, or a
    /// section of Settings. The page itself is hidden then, and has no keyboard.
    pub(crate) fn shows_native_page(&self) -> bool {
        self.shows_start_page() || self.native_settings().is_some()
    }

    /// Changes a setting from Settings in GPUI, as the page's form would, on the profile as it is
    /// now.
    pub(crate) fn change_setting(
        &mut self,
        key: &str,
        value: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.publish_internal_pages(cx);
        if self.internal_pages.change(key, value) {
            self.apply_internal_pages(window, cx);
        }
        cx.notify();
    }

    /// Goes to a section of Settings from the list, as the page's links do: what the window draws
    /// follows the address.
    pub(crate) fn open_settings_section(
        &mut self,
        address: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.settings_search
            .update(cx, |input, cx| input.set_text("", cx));
        self.command(NavigationCommand::Load(address.to_owned()));
        window.focus(&self.page_focus);
        cx.notify();
    }

    /// Return in the search over the list of sections: the first section it found.
    pub(super) fn submit_settings_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let query = self.settings_search.read(cx).text().to_owned();
        if let Some(address) = first_match(&query) {
            self.open_settings_section(&address, window, cx);
        }
    }
}
