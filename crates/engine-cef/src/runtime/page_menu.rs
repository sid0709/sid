//! The entries extensions added to a page's menu: Sid shows them in its own menu and Chromium runs
//! the one the person picks (`client/context_menu/items.rs`).

use browser_core::TabId;

use super::Engine;

impl Engine {
    /// Runs entry `command` (a number of a `PageMenuItem::Command`) of tab `tab`'s page menu. False
    /// when that page has no menu waiting or the number is not an extension's.
    pub fn run_page_menu_command(&self, tab: TabId, command: i32) -> bool {
        self.pages
            .get(&tab)
            .is_some_and(|page| page.run_menu_command(command))
    }

    /// Lets go of every page menu that waits for an entry to be picked: the menu was closed, or
    /// another entry (one of Sid's own) was chosen. Nothing happens where none waits.
    pub fn cancel_page_menu(&self) {
        for page in self.pages.values() {
            page.cancel_menu();
        }
    }
}
