use std::io;

use browser_core::{TabId, Tabs};
use engine_cef::Viewport;
use gpui::{
    AnyElement, App, Context, DispatchPhase, IntoElement as _, MouseUpEvent, Pixels, Point,
    Window, WeakEntity, canvas, prelude::*,
};
use raw_window_handle::HasWindowHandle as _;

use super::{
    BrowserWindow,
    screen::{release_point, window_frame},
};
use crate::{app, chrome::tabs::DraggingTab};

impl BrowserWindow {
    pub(crate) fn move_tab_to_window(
        &mut self,
        id: TabId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.tabs.iter().find(|tab| tab.id == id) else {
            return;
        };
        let mut tabs = Tabs::default();
        let target_id = tabs.receive(tab);
        self.close_popup(window, cx);
        let result = self.transfer_tab(id, target_id, tabs, cx);
        if let Err(error) = result {
            self.context_error("Could not move the tab", &error.to_string(), window, cx);
            return;
        }
        self.tabs.detach(id);
        self.ensure_tab(window, cx);
    }

    fn transfer_tab(
        &mut self,
        id: TabId,
        target_id: TabId,
        tabs: Tabs,
        cx: &mut Context<Self>,
    ) -> io::Result<()> {
        let sibling = self.engine.sibling_window();
        let target = app::open_transfer_window(self.kind, tabs, sibling, cx)?;
        target
            .update(cx, |browser, window, cx| {
                let viewport = Viewport {
                    x: 0,
                    y: 0,
                    width: 1,
                    height: 1,
                    scale: window.scale_factor(),
                };
                let result = window
                    .window_handle()
                    .map_err(|error| io::Error::other(error.to_string()))
                    .and_then(|parent| {
                        self.engine
                            .move_page(id, &mut browser.engine, target_id, parent, viewport)
                    });
                if result.is_ok() {
                    browser.selection_changed(window, cx);
                    window.activate_window();
                } else {
                    browser.prepare_to_close(false);
                    window.remove_window();
                }
                result
            })
            .map_err(io::Error::other)?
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
                let dragging = cx.try_global::<DraggingTab>().map(|dragging| dragging.0);
                cx.remove_global::<DraggingTab>();
                let Some(dragging) = dragging.filter(|_| cx.has_active_drag()) else {
                    return;
                };
                let size = window.viewport_size();
                let inside = event.position.x >= Pixels::ZERO
                    && event.position.y >= Pixels::ZERO
                    && event.position.x < size.width
                    && event.position.y < size.height;
                if inside {
                    return;
                }
                let point = release_point(event, window);
                let view = view.clone();
                window
                    .spawn(cx, async move |cx| {
                        let _ = view.update_in(cx, |browser, window, cx| {
                            browser.tear_off_tab(dragging, point, window, cx)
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
    /// A tab released outside this window: into the window under the pointer when it is one of
    /// the same profile, else into a window of its own. Without a known pointer position, a
    /// window of its own.
    pub(crate) fn tear_off_tab(
        &mut self,
        id: TabId,
        point: Option<Point<Pixels>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.kind.is_private()
            || !self
                .tabs
                .iter()
                .any(|tab| tab.id == id && !tab.pinned)
        {
            return;
        }
        let current = gpui::Window::window_handle(window).window_id();
        let target = point.and_then(|point| {
            cx.windows()
                .into_iter()
                .filter(|handle| handle.window_id() != current)
                .filter_map(|handle| handle.downcast::<BrowserWindow>())
                .find_map(|handle| {
                    handle
                        .update(cx, |browser, window, _| {
                            (browser.profile_id == self.profile_id
                                && !browser.kind.is_private()
                                && !browser.closing
                                && window_frame(window)
                                    .is_some_and(|frame| frame.contains(&point)))
                            .then_some(())
                        })
                        .ok()
                        .flatten()
                        .map(|()| handle)
                })
        });
        match target {
            Some(target) => {
                if let Err(error) = self.transfer_into(id, target, window, cx) {
                    self.context_error("Could not move the tab", &error.to_string(), window, cx);
                }
            }
            None => self.move_tab_to_window(id, window, cx),
        }
    }

    /// Moves a tab's live page into a window that is already open, and selects it there.
    fn transfer_into(
        &mut self,
        id: TabId,
        target: gpui::WindowHandle<BrowserWindow>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> io::Result<()> {
        let Some(tab) = self.tabs.iter().find(|tab| tab.id == id).cloned() else {
            return Ok(());
        };
        target
            .update(cx, |browser, target_window, cx| {
                let target_id = browser.tabs.receive(&tab);
                if let Some(name) = tab.container.as_deref() {
                    browser.engine.set_container(target_id, Some(name));
                }
                let viewport = Viewport {
                    x: 0,
                    y: 0,
                    width: 1,
                    height: 1,
                    scale: target_window.scale_factor(),
                };
                let parent = target_window
                    .window_handle()
                    .map_err(|error| io::Error::other(error.to_string()))?;
                self.engine
                    .move_page(id, &mut browser.engine, target_id, parent, viewport)?;
                browser.selection_changed(target_window, cx);
                target_window.activate_window();
                Ok::<(), io::Error>(())
            })
            .map_err(io::Error::other)??;
        self.tabs.detach(id);
        self.ensure_tab(window, cx);
        Ok(())
    }
}
