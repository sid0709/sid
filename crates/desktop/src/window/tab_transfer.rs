use std::io;

use browser_core::{DropAt, Tab, TabId, Tabs};
use engine_cef::Viewport;
use gpui::{
    AnyElement, App, Context, DispatchPhase, IntoElement as _, MouseUpEvent, Pixels, Point,
    WeakEntity, Window, canvas, prelude::*,
};
use raw_window_handle::HasWindowHandle as _;

use super::{
    BrowserWindow,
    screen::{release_point, window_frame},
    tab_drag::new_window_origin,
};
use crate::{app, chrome::tabs::DraggingTab};

impl BrowserWindow {
    /// A tab into a window of its own, as the tab's menu says.
    pub(crate) fn move_tab_to_window(
        &mut self,
        id: TabId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.move_tabs_to_window(&[id], None, window, cx);
    }

    /// The tabs, in the order of the strip, with what the window knows of each.
    fn tabs_to_move(&self, ids: &[TabId]) -> Vec<(TabId, Tab)> {
        self.tabs
            .strip_order()
            .into_iter()
            .filter(|id| ids.contains(id))
            .filter_map(|id| Some((id, self.tabs.iter().find(|tab| tab.id == id)?.clone())))
            .collect()
    }

    /// Tabs into a window of their own, whose top left corner is where the pointer was let go
    /// (`at`, on the screen) when the platform says so. Their pages stay as they are. The tab that
    /// was in front stays in front there.
    pub(crate) fn move_tabs_to_window(
        &mut self,
        ids: &[TabId],
        at: Option<Point<Pixels>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (ids, tabs): (Vec<TabId>, Vec<Tab>) = self.tabs_to_move(ids).into_iter().unzip();
        if ids.is_empty() {
            return;
        }
        let front = self
            .tabs
            .active()
            .and_then(|active| ids.iter().position(|id| *id == active.id));
        let mut fresh = Tabs::default();
        let target_ids = fresh.receive_all(&tabs, None, front);
        self.close_popup(window, cx);
        let (moved, failure) = self.transfer_tabs(&ids, &target_ids, fresh, at, cx);
        self.finish_transfer(&moved, failure, window, cx);
    }

    /// Opens the window the tabs go to, and moves their pages into it. Returns the tabs that
    /// moved, and why the others did not.
    fn transfer_tabs(
        &mut self,
        ids: &[TabId],
        target_ids: &[TabId],
        tabs: Tabs,
        at: Option<Point<Pixels>>,
        cx: &mut Context<Self>,
    ) -> (Vec<TabId>, Option<io::Error>) {
        let sibling = self.engine.sibling_window();
        let target = match app::open_transfer_window(
            self.kind,
            tabs,
            sibling,
            at.map(new_window_origin),
            cx,
        ) {
            Ok(target) => target,
            Err(error) => return (Vec::new(), Some(error)),
        };
        let result = target.update(cx, |browser, window, cx| {
            let (moved, failure) = self.move_pages(ids, target_ids, browser, window);
            if moved.is_empty() {
                browser.prepare_to_close(false, cx);
                window.remove_window();
            } else {
                browser.selection_changed(window, cx);
                window.activate_window();
            }
            (moved, failure)
        });
        match result {
            Ok(result) => result,
            Err(error) => (Vec::new(), Some(io::Error::other(error))),
        }
    }

    /// Moves the pages of tabs of this window into the window `browser` is, to the tabs it made
    /// for them. A page that cannot move leaves its tab here, and ends the moving; the tabs
    /// the window made for the pages left are taken out of it again.
    fn move_pages(
        &mut self,
        ids: &[TabId],
        target_ids: &[TabId],
        browser: &mut BrowserWindow,
        window: &mut Window,
    ) -> (Vec<TabId>, Option<io::Error>) {
        let viewport = Viewport {
            x: 0,
            y: 0,
            width: 1,
            height: 1,
            scale: window.scale_factor(),
        };
        let mut moved = Vec::new();
        let mut failure = None;
        for (id, target_id) in ids.iter().zip(target_ids) {
            if self.background_run_owns(*id) {
                failure = Some(io::Error::other(crate::locale::t(
                    "Stop the agent task before moving this tab.",
                )));
                break;
            }
            let result = window
                .window_handle()
                .map_err(|error| io::Error::other(error.to_string()))
                .and_then(|parent| {
                    self.engine
                        .move_page(*id, &mut browser.engine, *target_id, parent, viewport)
                });
            match result {
                Ok(()) => moved.push(*id),
                Err(error) => {
                    failure = Some(error);
                    break;
                }
            }
        }
        for target_id in target_ids.iter().skip(moved.len()) {
            browser.tabs.detach(*target_id);
        }
        (moved, failure)
    }

    /// The tabs have left this window: forgets them, and closes the window if none is left.
    fn finish_transfer(
        &mut self,
        moved: &[TabId],
        failure: Option<io::Error>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for id in moved {
            self.tabs.detach(*id);
            self.favicons.remove(*id, window);
            self.forget_translation(*id);
            self.discard_tab_preview(*id, window);
        }
        if let Some(error) = failure {
            self.context_error("Could not move the tab", &error.to_string(), window, cx);
        }
        if !moved.is_empty() && self.tabs.iter().next().is_none() {
            // Every tab left: the window went with them.
            self.prepare_to_close(false, cx);
            window.remove_window();
        } else if !moved.is_empty() {
            self.ensure_tab(window, cx);
        }
    }
}

/// A window-wide listener for the release of a tab drag. It is registered while painting, so
/// that it also hears a release made outside the window, which the window still receives.
pub(crate) fn tear_off_listener(view: WeakEntity<BrowserWindow>) -> AnyElement {
    canvas(
        |_, _, _| (),
        move |_, _, window, _| {
            let view = view.clone();
            window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx: &mut App| {
                if phase != DispatchPhase::Bubble {
                    return;
                }
                // The record goes with every release, even one that ends no drag, so a drag that
                // ended some other way cannot be taken for a later one.
                let dragging = DraggingTab::take(cx);
                if dragging.is_none() || !cx.has_active_drag() {
                    return;
                }
                let pointer = event.position;
                let screen = release_point(event, window);
                let view = view.clone();
                window
                    .spawn(cx, async move |cx| {
                        let _ = view.update_in(cx, |browser, window, cx| {
                            browser.end_tab_drag(pointer, screen, window, cx)
                        });
                    })
                    .detach();
            });
        },
    )
    .absolute()
    .size_full()
    .into_any_element()
}

impl BrowserWindow {
    /// Tabs let go away from the strip, at `screen` where the platform says: into the strip of the
    /// window of the same profile that is there, at the place they were let go on, else into a
    /// window of their own. Without a known pointer position, a window of their own.
    pub(crate) fn leave_strip(
        &mut self,
        ids: Vec<TabId>,
        screen: Option<Point<Pixels>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.kind.is_private() {
            return;
        }
        let target = screen.and_then(|screen| self.strip_under(screen, window, cx));
        match target {
            Some((target, at)) => {
                if let Err(error) = self.transfer_into(&ids, target, at, window, cx) {
                    self.context_error("Could not move the tab", &error.to_string(), window, cx);
                }
            }
            None => self.move_tabs_to_window(&ids, screen, window, cx),
        }
    }

    /// The window whose strip is at `screen`, front to back where the platform says what is in
    /// front, with the place in its strip. Only windows of the same profile, none of them private.
    pub(super) fn strip_under(
        &self,
        screen: Point<Pixels>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<(gpui::WindowHandle<BrowserWindow>, Option<DropAt>)> {
        let current = gpui::Window::window_handle(window).window_id();
        let windows = cx.window_stack().unwrap_or_else(|| cx.windows());
        windows
            .into_iter()
            .filter(|handle| handle.window_id() != current)
            .filter_map(|handle| handle.downcast::<BrowserWindow>())
            .find_map(|handle| {
                handle
                    .update(cx, |browser, window, _| {
                        if browser.profile_id != self.profile_id
                            || browser.kind.is_private()
                            || browser.closing
                        {
                            return None;
                        }
                        let frame = window_frame(window)?;
                        frame
                            .contains(&screen)
                            .then(|| browser.drop_target(screen - frame.origin))
                            .flatten()
                    })
                    .ok()
                    .flatten()
                    .map(|at| (handle, at))
            })
    }

    /// Moves tabs' live pages into a window that is already open, to the place `at` in its strip,
    /// and shows there the tab that was in front here.
    fn transfer_into(
        &mut self,
        ids: &[TabId],
        target: gpui::WindowHandle<BrowserWindow>,
        at: Option<DropAt>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> io::Result<()> {
        let (ids, tabs): (Vec<TabId>, Vec<Tab>) = self.tabs_to_move(ids).into_iter().unzip();
        if ids.is_empty() {
            return Ok(());
        }
        let front = self
            .tabs
            .active()
            .and_then(|active| ids.iter().position(|id| *id == active.id));
        let (moved, failure) = target
            .update(cx, |browser, target_window, cx| {
                let target_ids = browser.tabs.receive_all(&tabs, at, front);
                // The engine of the window must know a tab's container before its page arrives.
                for (tab, target_id) in tabs.iter().zip(&target_ids) {
                    if let Some(name) = tab.container.as_deref() {
                        browser.engine.set_container(*target_id, Some(name));
                    }
                }
                let result = self.move_pages(&ids, &target_ids, browser, target_window);
                browser.selection_changed(target_window, cx);
                target_window.activate_window();
                result
            })
            .map_err(io::Error::other)?;
        self.finish_transfer(&moved, failure, window, cx);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use browser_core::Tabs;
    use gpui::{
        Modifiers, MouseButton, TestAppContext, VisualTestContext, WeakEntity, point, px, size,
    };

    use super::{BrowserWindow, tear_off_listener};
    use crate::chrome::tabs::DraggingTab;

    /// A window with the listener drawn in it, as the browser window draws it. The listener only
    /// reaches for its window when a tab drag ends outside, which none of these tests do.
    fn window_with_listener(cx: &mut TestAppContext) -> &mut VisualTestContext {
        let cx = cx.add_empty_window();
        cx.draw(point(px(0.), px(0.)), size(px(400.), px(300.)), |_, _| {
            tear_off_listener(WeakEntity::<BrowserWindow>::new_invalid())
        });
        cx
    }

    fn release(cx: &mut VisualTestContext, button: MouseButton) {
        cx.simulate_mouse_up(point(px(20.), px(20.)), button, Modifiers::none());
    }

    /// Every release of a mouse button in the window reaches the listener, and nearly all of them
    /// end no tab drag. One of those used to panic, and a panic in a mouse handler ends the whole
    /// browser.
    #[test]
    fn a_release_that_ends_no_tab_drag_is_harmless() {
        for button in [MouseButton::Left, MouseButton::Middle, MouseButton::Right] {
            let mut cx = TestAppContext::single();
            let cx = window_with_listener(&mut cx);
            release(cx, button);
            assert!(!cx.update(|_, cx| cx.has_global::<DraggingTab>()));
        }
    }

    /// A drag that ended some other way than a release leaves its record behind. The next release
    /// clears it, so it can never be taken for a later drag.
    #[test]
    fn a_release_clears_the_record_of_a_drag_that_is_over() {
        let mut cx = TestAppContext::single();
        let id = Tabs::default().open("https://example.com".into());
        let cx = window_with_listener(&mut cx);
        cx.update(|_, cx| cx.set_global(DraggingTab(id)));
        release(cx, MouseButton::Left);
        assert!(!cx.update(|_, cx| cx.has_global::<DraggingTab>()));
    }
}
