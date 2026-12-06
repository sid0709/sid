//! The page menu that Chromium waits on while Sid shows its own (`Events::hold_menu`).

use cef::{EventFlags, ImplRunContextMenuCallback as _};

use super::Page;

impl Page {
    /// Runs entry `command` of the page menu Chromium is waiting on, which ends that menu. Only the
    /// numbers Chromium gives extensions' entries run: the menu's other entries are Sid's. False
    /// when no menu waits or the number is not an extension's.
    pub(crate) fn run_menu_command(&self, command: i32) -> bool {
        if !crate::client::is_extension_command(command) {
            return false;
        }
        let Some(callback) = self.events.take_menu() else {
            return false;
        };
        callback.cont(command, EventFlags::default());
        true
    }

    /// Ends the page menu Chromium is waiting on without running anything, if one waits.
    pub(crate) fn cancel_menu(&self) {
        if let Some(callback) = self.events.take_menu() {
            callback.cancel();
        }
    }
}
