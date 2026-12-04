use std::time::{Duration, Instant};

use gpui::{App, Context};

use super::BrowserWindow;
use crate::{app, chrome::popup::Popup};

/// How often the open shield card is drawn again for a page that keeps asking for things.
const COUNTS_EVERY: Duration = Duration::from_millis(100);

impl BrowserWindow {
    /// Shows the blocker as it now is, in Settings too.
    pub(crate) fn show_shields(&mut self, cx: &mut Context<Self>) {
        self.publish_internal_pages(cx);
        if self
            .tabs
            .active()
            .is_some_and(|tab| tab.address.starts_with("sid://settings/privacy"))
        {
            self.refresh_settings_page();
        }
        cx.notify();
    }

    /// Whether the window's profile blocks ads; a guest window does as the Default one.
    pub(crate) fn profile_blocks_ads(&self, cx: &App) -> bool {
        app::directory(cx)
            .get(self.kind.network())
            .is_none_or(|profile| profile.blocks())
    }

    /// Whether the blocker works on the shown page: on in the app, in the window's profile,
    /// and for the page's site.
    pub(crate) fn blocks_on_page(&self, cx: &App) -> bool {
        let rules = app::shields::rules(cx);
        rules.enabled
            && self.profile_blocks_ads(cx)
            && self
                .tabs
                .active()
                .is_some_and(|tab| !rules.allows(&tab.address))
    }

    /// Turns blocking on or off for a site from its card, and loads the page again so.
    pub(crate) fn set_site_blocking(&mut self, site: &str, blocks: bool, cx: &mut Context<Self>) {
        app::shields::change(cx, |rules| rules.set_blocking(site, blocks));
        self.reload(false);
        cx.notify();
    }

    /// Turns the blocker on again for every site, from the shield's card.
    pub(crate) fn turn_blocking_on(&mut self, cx: &mut Context<Self>) {
        app::shields::change(cx, |rules| rules.enabled = true);
        self.reload(false);
        cx.notify();
    }

    /// Draws the open shield card again as its page's counts grow.
    pub(crate) fn watch_shield_counts(&mut self, cx: &mut Context<Self>) {
        if self.popup != Some(Popup::Shields) {
            self.shield_counts = None;
            return;
        }
        let Some(counts) = self
            .tabs
            .active()
            .map(|tab| self.engine.shield_counts(tab.id))
        else {
            return;
        };
        let due = self
            .shield_counts
            .is_none_or(|(shown, at)| shown != counts && at.elapsed() >= COUNTS_EVERY);
        if due {
            self.shield_counts = Some((counts, Instant::now()));
            cx.notify();
        }
    }
}
