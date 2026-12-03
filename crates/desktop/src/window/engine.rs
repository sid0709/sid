use browser_core::{EngineEvent, NEW_TAB, NavigationCommand};
use engine_cef::Viewport;
use gpui::{Context, SharedString, Window};
use raw_window_handle::HasWindowHandle;

use super::BrowserWindow;

impl BrowserWindow {
    pub(super) fn poll(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.closing {
            return false;
        }
        self.apply_internal_pages(window, cx);
        for event in self.engine.take_events() {
            match event {
                EngineEvent::Shortcut(id, shortcut) => {
                    if self.tabs.active().is_some_and(|tab| tab.id == id) {
                        window.dispatch_action(crate::keymap::action_for(shortcut), cx);
                    }
                }
                EngineEvent::PageMenu(id, menu) => {
                    if !self.full_agent && self.tabs.active().is_some_and(|tab| tab.id == id) {
                        let location = (menu.x as f32, menu.y as f32);
                        self.page_menu = menu;
                        if let Some(bounds) = self.viewport.bounds() {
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
                }
                EngineEvent::OpenTab(source, address) => {
                    if (self.sidebar.follows_popup(source)
                        || self
                            .full_run
                            .as_ref()
                            .is_some_and(|run| run.follows_popup(source)))
                        && self.tabs.active().is_some_and(|tab| tab.id == source)
                    {
                        self.engine
                            .command(source, NavigationCommand::Load(address));
                    } else {
                        self.tabs.open(address);
                        self.selection_changed(window, cx);
                    }
                }
                EngineEvent::Closed(id) => {
                    if self.tabs.close(id) {
                        self.ensure_tab(window, cx);
                    }
                }
                event => {
                    let visited = match &event {
                        EngineEvent::Navigation(id, nav) if !nav.loading => Some(*id),
                        _ => None,
                    };
                    if self.tabs.apply(event) {
                        if let Some(id) = visited
                            && let Some(tab) = self.tabs.iter().find(|tab| tab.id == id)
                            && self.profile.record_visit(tab.label(), &tab.address)
                        {
                            self.save_profile();
                        }
                        self.refresh_selected(window, cx);
                    }
                }
            }
        }
        if self.full_agent || self.shows_start_page() {
            if self.engine.has_active_page() {
                self.engine.focus(false);
                self.engine.hide_active();
            }
        } else if let (Some(viewport), Some(tab), Ok(parent)) = (
            self.viewport.bounds(),
            self.tabs.active(),
            HasWindowHandle::window_handle(window),
        ) {
            let error = match self.engine.show(tab.id, &tab.address, parent, viewport) {
                Ok(changed) => {
                    if changed {
                        self.engine.focus(self.page_focus.is_focused(window));
                    }
                    None
                }
                Err(error) => Some(SharedString::from(error.to_string())),
            };
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            self.engine.set_overlay(self.viewport.overlay());
            if self.error != error {
                self.error = error;
                cx.notify();
            }
        }
        if self.full_agent
            && let (Some(run), Some(tab), Ok(parent)) = (
                &self.full_run,
                self.tabs.active(),
                HasWindowHandle::window_handle(window),
            )
            && run.tab == tab.id
            && tab.address != NEW_TAB
        {
            let viewport = self.viewport.bounds().unwrap_or_else(|| {
                let size = window.viewport_size();
                Viewport {
                    x: 0,
                    y: 0,
                    width: (size.width.to_f64() as i32).max(1),
                    height: (size.height.to_f64() as i32).max(1),
                    scale: window.scale_factor(),
                }
            });
            if let Err(error) = self
                .engine
                .prepare_page(tab.id, &tab.address, parent, viewport)
            {
                self.finish_full_agent(Err(error.to_string()), cx);
            }
        }
        self.poll_full_agent(window, cx);
        self.poll_agent(window, cx);
        #[cfg(target_os = "linux")]
        if self
            .viewport
            .update_frames(self.tabs.active().map(|tab| tab.id), &self.engine, window)
        {
            cx.notify();
        }
        true
    }
}
