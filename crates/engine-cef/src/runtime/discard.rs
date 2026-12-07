//! Discarding: a hidden tab's page is dropped to free its memory, and loads again when the
//! tab is next shown. The tab itself stays open and no close is reported. Also the sound
//! each page reports.

use std::time::{Duration, Instant};

use browser_core::{EngineEvent, TabId};

use super::Engine;

/// How often hidden tabs are looked at for discarding.
const LOOK_EVERY: Duration = Duration::from_secs(5);

impl Engine {
    /// Discards the pages of tabs hidden for at least `after`. Zero turns discarding off.
    /// Skipped: the shown pages, pages not on the web, pages `keep` names, pages that are
    /// loading or playing sound, and every page while a download runs. Cheap to call on
    /// every frame.
    pub fn discard_idle_tabs(&mut self, after: Duration, keep: impl Fn(TabId, &str) -> bool) {
        if after.is_zero() || self.closing || self.last_discard_check.elapsed() < LOOK_EVERY {
            return;
        }
        self.last_discard_check = Instant::now();
        let downloads = self.downloads.snapshot().iter().any(|download| {
            matches!(
                download.state,
                crate::DownloadState::Pending | crate::DownloadState::Receiving(_)
            )
        });
        if downloads {
            return;
        }
        let shown = [self.active, self.secondary];
        let now = Instant::now();
        let discard: Vec<TabId> = self
            .pages
            .iter()
            .filter(|(id, _)| !shown.contains(&Some(**id)) && !self.background.contains(id))
            // A tab whose Developer Tools are up keeps its page: the tools would lose it.
            .filter(|(_, page)| !page.devtools_open())
            .filter_map(|(&id, page)| {
                let hidden = page.hidden_since()?;
                if now.duration_since(hidden) < after || page.is_loading() {
                    return None;
                }
                let address = page.address();
                // A frozen page runs no script, so it cannot have begun to play since.
                let quiet = page.is_frozen() || page.playing_since(hidden) == Some(false);
                let discardable = address.starts_with("http") && !keep(id, &address) && quiet;
                discardable.then_some(id)
            })
            .collect();
        for id in discard {
            self.discard_page(id);
        }
    }

    /// Drops a tab's native page without reporting its close, and forgets it as shown. The
    /// page is kept alive until Chromium has finished closing it.
    pub(super) fn discard_page(&mut self, id: TabId) {
        self.permissions.cancel(id);
        self.background.remove(&id);
        for shown in [&mut self.active, &mut self.secondary] {
            if *shown == Some(id) {
                *shown = None;
            }
        }
        if let Some(mut page) = self.pages.remove(&id) {
            page.discard();
            self.runtime.retire(vec![page], self.group.clone());
        }
    }

    /// Asks each page whether it is playing sound, now and then, and reports each change.
    pub(super) fn sample_sound(&mut self) {
        for (&id, page) in &mut self.pages {
            if let Some(playing) = page.sample_sound() {
                let _ = self.sender.send(EngineEvent::Audible(id, playing));
            }
        }
    }
}
