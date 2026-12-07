use std::time::{Duration, Instant};

use browser_core::TabId;

use super::Engine;

impl Engine {
    pub fn pause_idle_tabs(&mut self, minutes: u16, preserve: impl Fn(TabId, &str) -> bool) {
        if self.last_idle_check.elapsed() < Duration::from_secs(2) {
            return;
        }
        self.last_idle_check = Instant::now();
        let downloads = self.downloads.snapshot().iter().any(|download| {
            matches!(
                download.state,
                crate::DownloadState::Pending | crate::DownloadState::Receiving(_)
            )
        });
        let active = [self.active, self.secondary];
        for (&id, page) in &mut self.pages {
            if active.contains(&Some(id)) || self.background.contains(&id) {
                continue;
            }
            let address = page.address();
            if minutes == 0 || downloads || !address.starts_with("http") || preserve(id, &address) {
                page.allow_background();
            } else {
                page.pause_when_idle(Duration::from_secs(u64::from(minutes) * 60));
            }
        }
    }
}
