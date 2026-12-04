use browser_core::TabId;
use cef::{CefString, ImplFrame};

use super::Engine;

impl Engine {
    pub fn set_internal_appearance(&self, light: bool) {
        for &tab in self.pages.keys() {
            self.update_internal_appearance(tab, light);
        }
    }

    pub fn update_internal_appearance(&self, tab: TabId, light: bool) {
        let Some(frame) = self.pages.get(&tab).and_then(crate::page::Page::main_frame) else {
            return;
        };
        let address = CefString::from(&frame.url());
        if !address.to_string().starts_with("sid://") {
            return;
        }
        let script = if light {
            "if (location.protocol === 'sid:' && document.documentElement) document.documentElement.dataset.theme = 'light';"
        } else {
            "if (location.protocol === 'sid:' && document.documentElement) document.documentElement.dataset.theme = 'dark';"
        };
        frame.execute_java_script(Some(&CefString::from(script)), Some(&address), 0);
    }
}
