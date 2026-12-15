//! What a window asks of Sid's own build of CEF to install a synced extension
//! (`crate::sid_engine::install`). On stock CEF it is not available and every answer says so.

use super::Engine;
use crate::sid_engine::install::{self, InstallOutcome};

impl Engine {
    /// Whether this window's engine installs extensions from the Chrome Web Store without a
    /// prompt, as Chrome Sync does: Sid's own build of CEF, in a regular window.
    pub fn installs_synced_extensions(&self) -> bool {
        !self.guest && install::available()
    }

    /// Installs extension `id` (at `version`, when known) from the Chrome Web Store into this
    /// window's profile, through any of its pages.
    pub fn install_synced_extension(&self, id: &str, version: &str) -> InstallOutcome {
        if !self.installs_synced_extensions() {
            return InstallOutcome::Failed;
        }
        let page = self
            .active
            .and_then(|tab| self.pages.get(&tab))
            .filter(|page| !page.is_closed())
            .or_else(|| self.pages.values().find(|page| !page.is_closed()));
        match page {
            Some(page) => install::install(page.browser_id(), id, version),
            None => InstallOutcome::Failed,
        }
    }
}
