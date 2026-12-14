//! Mouse gestures in a window: the right button held while the mouse moves.
//!
//! The page tells the window when the right button goes down, comes up and what path it took
//! (through the page bridge, from the person's own mouse only), once gestures are on for it. The
//! window turns the path into a gesture (`browser_core::GesturePreferences`) and does what the
//! person set it to do.
//!
//! Chromium asks for the page menu when the button goes down on a Mac and when it comes up on the
//! other systems, so the menu cannot be told from a gesture in time. While gestures are on, a page
//! menu waits (`browser_core::MenuHold`) until the page says how the button came up: a click shows
//! it, a gesture lets it go. A page that says nothing of its button gets its menu a moment late. With
//! gestures off nothing is held, and nothing is changed.

use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use browser_core::{GestureAction, MenuHold, MenuRelease, NavigationCommand, PageMenu, TabId};
use gpui::{Context, Window};

use super::BrowserWindow;

/// How often a page is told gestures are on again: a page that was reloaded forgets.
const TELL_EVERY: Duration = Duration::from_secs(2);

/// What a window keeps for gestures.
#[derive(Default)]
pub(super) struct Gestures {
    hold: MenuHold<(TabId, PageMenu), Instant>,
    /// What the pages were last told: gestures on or off, the threshold, and whether a held link
    /// is previewed.
    told_state: Option<(bool, u16, bool)>,
    /// The pages told, by the address they showed and when.
    told: HashMap<TabId, (String, Instant)>,
}

impl BrowserWindow {
    /// A page asked for its menu: shown now, or held while the right button may be a gesture.
    pub(super) fn page_menu_event(
        &mut self,
        id: TabId,
        menu: PageMenu,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.profile.preferences.gestures.enabled {
            self.show_page_menu(id, menu, window, cx);
            return;
        }
        if let Some(release) = self.gestures.hold.menu(id, (id, menu), Instant::now()) {
            self.settle_menu(release, window, cx);
        }
    }

    /// What the right button did on a page.
    pub(super) fn gesture_event(
        &mut self,
        tab: TabId,
        phase: &str,
        far: bool,
        points: &[[i32; 2]],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let preferences = &self.profile.preferences.gestures;
        if !preferences.enabled {
            return;
        }
        let now = Instant::now();
        match phase {
            "down" => self.gestures.hold.pressed(tab, now),
            // The button was let go some other way: no menu, no gesture.
            "cancel" => {
                if let Some(release) = self.gestures.hold.released(tab, true, now) {
                    self.settle_menu(release, window, cx);
                }
            }
            "up" => {
                let path: Vec<(f64, f64)> = points
                    .iter()
                    .map(|point| (f64::from(point[0]), f64::from(point[1])))
                    .collect();
                let action = if far {
                    preferences.action_for(&path)
                } else {
                    None
                };
                if let Some(release) = self.gestures.hold.released(tab, far, now) {
                    self.settle_menu(release, window, cx);
                }
                if let Some(action) = action {
                    self.run_gesture(action, tab, window, cx);
                }
            }
            _ => {}
        }
    }

    /// Every poll: a menu that waited too long is shown, and the pages are told gestures are on.
    pub(super) fn poll_gestures(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(release) = self.gestures.hold.tick(Instant::now()) {
            self.settle_menu(release, window, cx);
        }
        let preferences = &self.profile.preferences.gestures;
        let state = (
            preferences.enabled,
            preferences.threshold,
            preferences.peek_links,
        );
        let changed = self.gestures.told_state != Some(state);
        if !changed && !state.0 && !state.2 {
            return;
        }
        if changed {
            self.gestures.told_state = Some(state);
            self.gestures.told.clear();
            if !state.0 {
                // Turned off: what is held is shown.
                if let Some(release) = self
                    .gestures
                    .hold
                    .tick(Instant::now() + Duration::from_secs(60))
                {
                    self.settle_menu(release, window, cx);
                }
            }
            if !state.0 && !state.2 {
                // Both off: the pages stop watching.
                let script = told(false, 0, false);
                for tab in self.tabs.iter().map(|tab| tab.id).collect::<Vec<_>>() {
                    self.engine.run_page_script(tab, &script);
                }
                return;
            }
        }
        // On: the tab in front, and its split partner, are told now and again every so often.
        let script = told(
            state.0,
            self.profile.preferences.gestures.stroke() as u32,
            state.2,
        );
        let mut visible = Vec::new();
        visible.extend(self.tabs.active().map(|tab| tab.id));
        visible.extend(self.visible_split_partner());
        for id in visible {
            let Some(tab) = self.tabs.iter().find(|tab| tab.id == id) else {
                continue;
            };
            if !self.engine.has_page(id) || tab.navigation.loading {
                continue;
            }
            let fresh =
                self.gestures.told.get(&id).is_some_and(|(address, at)| {
                    *address == tab.address && at.elapsed() < TELL_EVERY
                });
            if !fresh {
                let address = tab.address.clone();
                self.engine.run_page_script(id, &script);
                self.gestures.told.insert(id, (address, Instant::now()));
            }
        }
    }

    /// A tab closed: what waits for it goes.
    pub(super) fn forget_gestures(&mut self, tab: TabId) {
        self.gestures.hold.forget(tab);
        self.gestures.told.remove(&tab);
    }

    fn settle_menu(
        &mut self,
        release: MenuRelease<(TabId, PageMenu)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match release {
            MenuRelease::Show((id, menu)) => self.show_page_menu(id, menu, window, cx),
            // The drag was a gesture: nobody will pick from a menu that Chromium may still wait on
            // (one with entries that extensions added).
            MenuRelease::Drop => self.engine.cancel_page_menu(),
        }
    }

    /// Shows a page's menu where the person asked for it.
    fn show_page_menu(
        &mut self,
        id: TabId,
        menu: PageMenu,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let visible = self.tabs.active().is_some_and(|tab| tab.id == id)
            || self.visible_split_partner() == Some(id);
        let bounds = visible.then(|| self.viewport.bounds_for(id)).flatten();
        engine_cef::diagnostic(
            "menu",
            &format!(
                "the window got a page menu: tab shown {visible}, bounds known {}, full agent {}",
                bounds.is_some(),
                self.full_agent
            ),
        );
        if self.full_agent || bounds.is_none() {
            // Not shown: Chromium is told so, and does not wait on it.
            self.engine.cancel_page_menu();
        }
        if !self.full_agent
            && let Some(bounds) = bounds
        {
            if self.tabs.activate(id) {
                self.selection_changed(window, cx);
            }
            let location = (menu.x as f32, menu.y as f32);
            self.page_menu = menu;
            self.show_context(
                crate::chrome::popup::Popup::Page,
                gpui::point(
                    gpui::px(bounds.x as f32 + location.0),
                    gpui::px(bounds.y as f32 + location.1),
                ),
                window,
                cx,
            );
        }
    }

    fn run_gesture(
        &mut self,
        action: GestureAction,
        tab: TabId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The page in front, or the one beside it that the gesture was made on.
        if self.tabs.active().is_none_or(|active| active.id != tab) {
            if self.visible_split_partner() == Some(tab) && self.tabs.activate(tab) {
                self.selection_changed(window, cx);
            } else {
                return;
            }
        }
        match action {
            GestureAction::Back => {
                self.engine.command(tab, NavigationCommand::Back);
            }
            GestureAction::Forward => {
                self.engine.command(tab, NavigationCommand::Forward);
            }
            GestureAction::Reload => {
                self.engine.command(tab, NavigationCommand::Reload);
            }
            GestureAction::NewTab => self.new_tab(window, cx),
            GestureAction::CloseTab => self.close_tabs(&[tab], window, cx),
            GestureAction::ReopenTab => self.reopen_tab(window, cx),
            GestureAction::PreviousTab => self.cycle(true, window, cx),
            GestureAction::NextTab => self.cycle(false, window, cx),
            GestureAction::ScrollTop => self
                .engine
                .run_page_script(tab, "scrollTo({ top: 0, behavior: 'smooth' });"),
            GestureAction::ScrollBottom => self.engine.run_page_script(
                tab,
                "scrollTo({ top: document.documentElement.scrollHeight, behavior: 'smooth' });",
            ),
            GestureAction::None => {}
        }
    }
}

/// What a page is told to watch for: the right button's gestures and their threshold, and links
/// held to preview them (`page_bridge.js`).
fn told(gestures: bool, threshold: u32, peek: bool) -> String {
    format!(
        "globalThis.__sidGestures = {{ on: {gestures}, threshold: {threshold} }}; \
         globalThis.__sidPeek = {{ on: {peek} }};"
    )
}
