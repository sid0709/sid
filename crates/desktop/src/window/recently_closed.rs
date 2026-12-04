use browser_core::Tabs;

use super::BrowserWindow;

impl BrowserWindow {
    /// Reads the profile's recently closed list into this window. The menus show the list as it
    /// was last read, so they read it again when they open.
    pub(crate) fn load_recently_closed(&mut self) {
        if let Some(disk) = &self.disk {
            self.tabs.set_closed_records(&disk.closed_records());
        }
    }

    /// Makes a change to the tabs that may close some of them. The profile's list is read first
    /// and written back afterwards, so an entry that another window added is not lost.
    pub(crate) fn change_tabs<R>(&mut self, change: impl FnOnce(&mut Tabs) -> R) -> R {
        let Some(disk) = &self.disk else {
            return change(&mut self.tabs);
        };
        self.tabs.set_closed_records(&disk.closed_records());
        let result = change(&mut self.tabs);
        disk.set_closed_records(self.tabs.closed_records());
        result
    }
}
