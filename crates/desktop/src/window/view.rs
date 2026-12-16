use browser_core::NavigationCommand;
use gpui::{Context, Div, ExternalPaths, Render, Window, div, prelude::*, px, rgb};

use crate::{
    address_bar::{NextSuggestion, PreviousSuggestion},
    chrome::{self, GUTTER, RailMode, bookmarks, popup, tabs, tabs::DraggedTab},
    keymap::*,
    toolbar,
};

use super::{BrowserWindow, rail_peek::flyout_shown};

mod banner;

use banner::{debugging_banner, with_debugging_banner};

impl Render for BrowserWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl gpui::IntoElement {
        // At most twice a second; one put off is taken by the window's tick (`pages/mod.rs`).
        if self.internal_pages.render_takes_snapshot() {
            self.publish_internal_pages(cx);
        }
        // The window shows something other than the browser: a toolbar menu's panel goes.
        #[cfg(target_os = "macos")]
        if self.private_lock.locked()
            || self.web_app.is_some()
            || (self.full_agent && self.agent.is_some())
            || self.tab_overview.is_open()
        {
            self.menu_panel.sync(None, window, cx);
        }
        if self.private_lock.locked() {
            return with_debugging_banner(self.lock_screen(cx));
        }
        if self.web_app.is_some() {
            return with_debugging_banner(self.app_view(window, cx));
        }
        if self.full_agent
            && let Some(agent) = &self.agent
        {
            return with_debugging_banner(agent.clone());
        }
        if self.tab_overview.is_open() {
            return with_debugging_banner(self.tab_overview_view(window, cx));
        }
        self.browser_view(window, cx).into_any_element()
    }
}

impl BrowserWindow {
    /// The colors of the window's chrome: the theme's, with the profile's accent and tint, and a
    /// private window's own canvas.
    pub(crate) fn chrome_palette(&self) -> crate::lively::Palette {
        let mut palette = chrome::palette(self.is_light());
        let private = self.kind.is_private();
        palette.accent = self.profile.accent.filter(|_| !private);
        if matches!(self.kind, crate::app::WindowProfile::Tor) {
            // A Tor window is told apart from every other at a glance: Tor's purple.
            palette.canvas = super::tor::CANVAS;
            palette.accent = Some(super::tor::ACCENT);
        } else if private {
            palette.canvas = 0x1d1d24;
        } else if let Some(tint) = &self.profile.preferences.theme_tint {
            palette.canvas = tint.canvas_color(palette.canvas, self.is_light());
        }
        palette
    }

    pub(crate) fn uses_horizontal_tabs(&self, width: f32) -> bool {
        self.profile.horizontal_tabs || width - self.sidebar.width(width) < 622.
    }

    fn browser_view(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let size = window.viewport_size();
        let width = size.width.to_f64() as f32;
        let (sidebar_progress, sidebar_moving) = self.sidebar.motion();
        let sidebar_expanded = self.sidebar.expanded_width(width);
        let sidebar_width = sidebar_expanded * sidebar_progress;
        let palette = self.chrome_palette();
        let private = self.kind.is_private();
        let horizontal = self.uses_horizontal_tabs(width);
        let mode = RailMode::of(&self.profile, horizontal);
        let (rail_width, moving) = if horizontal {
            (0., false)
        } else {
            self.horizontal_tab_scroll.hide();
            self.rail.width(mode)
        };
        let tabs_moving = self.tab_transitions.sync(&self.tabs);
        // The strips drawn now say where the tabs are, for a drag of tabs to find its place by.
        self.tab_drag.begin_frame();
        self.popup_openers.begin_frame();
        if moving || sidebar_moving || tabs_moving {
            window.request_animation_frame();
        }
        let page_width = width - sidebar_width - rail_width;
        // With the sidebar collapsed the toolbar is the window's top row, over the sidebar and
        // the page alike, so it is the window's width.
        let toolbar_on_top = mode.toolbar_on_top();
        let toolbar_right = if toolbar_on_top || self.profile.agent_panel_left {
            width
        } else {
            width - sidebar_width
        };
        self.settle_peek(mode, window, cx);
        let flyout = flyout_shown(mode, self.peek.is_open(), self.popup);
        let page_popup = self.popup.filter(|popup| {
            (rail_width == 0. || !popup.in_rail()) && (sidebar_width > 0. || !popup.composer())
        });
        // The page has one cut for what is drawn over it, and the flyout has it while it is
        // open. Its rows name the tabs, so the card that names one has nothing to add.
        let preview = if flyout {
            None
        } else {
            self.tab_preview().and_then(|preview| {
                super::tab_preview_card::render(self, preview, window, palette, horizontal)
            })
        };
        // On macOS a toolbar menu is a panel of its own, over the window and past its edges, so
        // that its bottom edge does not cut the menu off; the window only closes it when pressed.
        #[cfg(target_os = "macos")]
        let in_panel =
            self.menu_panel.usable() && page_popup.is_some_and(|popup| popup.toolbar_menu());
        #[cfg(not(target_os = "macos"))]
        let in_panel = false;
        #[cfg(target_os = "macos")]
        {
            let menu = page_popup.filter(|_| in_panel).map(|popup| {
                let placement = popup::toolbar::placement(self, popup, toolbar_right, horizontal);
                (popup, placement)
            });
            self.menu_panel.sync(menu, window, cx);
        }
        if page_popup.filter(|_| !in_panel).is_none() && preview.is_none() && !flyout {
            self.viewport.clear_overlay();
        }
        let root = self
            .shortcut_handlers(self.key_handlers(cx), cx)
            .size_full()
            .on_drag_move::<DraggedTab>(
                cx.listener(|view, event, window, cx| view.tab_drag_moved(event, window, cx)),
            )
            // Files dropped where no page is under them (a page takes its own).
            .on_drop(cx.listener(|view, files: &ExternalPaths, window, cx| {
                view.open_dropped_files(files.paths(), window, cx)
            }))
            .relative()
            .flex()
            .bg(if private && self.profile.workspaces.is_empty() {
                rgb(palette.canvas)
            } else {
                chrome::canvas(palette, self.tabs.workspace())
            })
            .text_color(rgb(palette.ink))
            .text_size(px(13.))
            .line_height(px(17.))
            .font_family(".SystemUIFont");
        let root = if toolbar_on_top {
            root.flex_col()
                .child(toolbar::render(
                    self, width, horizontal, rail_width, palette, window, cx,
                ))
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .child(tabs::collapsed(self, palette, cx))
                        .when(
                            sidebar_width > 0. && self.profile.agent_panel_left,
                            |body| {
                                body.child(self.sidebar.render(
                                    self,
                                    sidebar_width,
                                    sidebar_expanded,
                                    true,
                                    window,
                                    cx,
                                ))
                            },
                        )
                        .child(self.page_column(
                            page_width, horizontal, false, rail_width, palette, window, cx,
                        ))
                        .when(
                            sidebar_width > 0. && !self.profile.agent_panel_left,
                            |body| {
                                body.child(self.sidebar.render(
                                    self,
                                    sidebar_width,
                                    sidebar_expanded,
                                    false,
                                    window,
                                    cx,
                                ))
                            },
                        ),
                )
        } else {
            root.when(rail_width > 0., |root| {
                root.child(tabs::vertical(self, rail_width, palette, window, cx))
            })
            .when(
                sidebar_width > 0. && self.profile.agent_panel_left,
                |root| {
                    root.child(self.sidebar.render(
                        self,
                        sidebar_width,
                        sidebar_expanded,
                        true,
                        window,
                        cx,
                    ))
                },
            )
            .child(self.page_column(
                page_width, horizontal, true, rail_width, palette, window, cx,
            ))
            .when(
                sidebar_width > 0. && !self.profile.agent_panel_left,
                |root| {
                    root.child(self.sidebar.render(
                        self,
                        sidebar_width,
                        sidebar_expanded,
                        false,
                        window,
                        cx,
                    ))
                },
            )
        };
        root.when_some(preview, |root, preview| {
            root.child(gpui::deferred(preview).with_priority(2))
        })
        .when(flyout, |root| {
            root.child(gpui::deferred(tabs::flyout(self, palette, cx)).with_priority(1))
        })
        .child(super::tab_transfer::tear_off_listener(cx.weak_entity()))
        .child(self.layout_follower(cx))
        .when_some(self.split_drop_zone(palette), |root, zone| {
            root.child(gpui::deferred(zone).with_priority(1))
        })
        .when_some(page_popup, |root, popup| {
            root.child(
                gpui::deferred(if popup.composer() {
                    crate::sidebar::composer::overlay(
                        self,
                        popup,
                        width,
                        size.height.to_f64() as f32,
                        palette,
                        window,
                        cx,
                    )
                    .into_any_element()
                } else if popup.toolbar_menu() && in_panel {
                    popup::toolbar::press_outside(self, popup, toolbar_right, horizontal, cx)
                        .into_any_element()
                } else if popup.toolbar_menu() {
                    popup::toolbar::overlay(
                        self,
                        popup,
                        toolbar_right,
                        size.height.to_f64() as f32,
                        horizontal,
                        palette,
                        cx,
                    )
                    .into_any_element()
                } else if let popup::Popup::AddFolder(parent) = popup {
                    popup::folder_dialog::overlay(
                        self,
                        parent,
                        (width, size.height.to_f64() as f32),
                        palette,
                        window,
                        cx,
                    )
                    .into_any_element()
                } else {
                    page_overlay(
                        self,
                        popup,
                        width,
                        size.height.to_f64() as f32,
                        palette,
                        window,
                        cx,
                    )
                    .into_any_element()
                })
                .with_priority(2),
            )
        })
    }

    /// What is beside the sidebar: the strip of tabs across the top when the tabs are there, the
    /// toolbar unless it runs over the sidebar, the bars, and the page.
    #[allow(clippy::too_many_arguments)]
    fn page_column(
        &mut self,
        page_width: f32,
        horizontal: bool,
        toolbar_here: bool,
        rail_width: f32,
        palette: crate::lively::Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .when(horizontal, |column| {
                column.child(tabs::horizontal(self, page_width, palette, window, cx))
            })
            .when(toolbar_here, |column| {
                column.child(toolbar::render(
                    self, page_width, horizontal, rail_width, palette, window, cx,
                ))
            })
            .children(bookmarks::bar(self, rail_width > 0., palette, cx))
            .children(debugging_banner())
            .children(self.tor_bar(palette, cx))
            .children(self.find_bar(palette, cx))
            .children(self.default_browser_bar(palette, cx))
            .children(self.https_fallback_bar(palette, cx))
            .children(self.control_bar_shown(palette, cx))
            .children(self.fill_bar(palette, cx))
            .children(self.sign_in_bar(palette, cx))
            .children(self.received_tab_bar(palette, cx))
            .child(
                div()
                    .relative()
                    .ml(px(if rail_width > 0. { 4. } else { GUTTER }))
                    .mr(px(GUTTER))
                    .mb(px(GUTTER))
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(self.viewport.render(self, page_width, palette, window, cx))
                    .children(self.link_preview_modal(palette, cx)),
            )
    }
}

impl BrowserWindow {
    pub(super) fn key_handlers(&self, cx: &Context<Self>) -> Div {
        div()
            .key_context("Browser")
            .on_action(cx.listener(|view, _: &Back, _, _| view.command(NavigationCommand::Back)))
            .on_action(
                cx.listener(|view, _: &Forward, _, _| view.command(NavigationCommand::Forward)),
            )
            .on_action(cx.listener(|view, _: &Refresh, _, _| view.reload(false)))
            .on_action(
                cx.listener(|view, _: &FocusAddress, window, cx| view.focus_address(window, cx)),
            )
            .on_action(cx.listener(|view, _: &NewTab, window, cx| view.request_new_tab(window, cx)))
            .on_action(cx.listener(|view, _: &NewWindow, window, cx| {
                view.open_new_window(view.kind.regular(), window, cx);
            }))
            .on_action(cx.listener(|view, _: &Incognito, window, cx| {
                view.open_new_window(view.kind.incognito(), window, cx);
            }))
            .on_action(cx.listener(|view, _: &FindPage, window, cx| view.show_find(window, cx)))
            .on_action(cx.listener(|view, _: &ZoomIn, _, cx| view.change_zoom(Some(true), cx)))
            .on_action(cx.listener(|view, _: &ZoomOut, _, cx| view.change_zoom(Some(false), cx)))
            .on_action(cx.listener(|view, _: &ResetZoom, _, cx| view.change_zoom(None, cx)))
            .on_action(
                cx.listener(|view, _: &CloseTab, window, cx| view.close_for_shortcut(window, cx)),
            )
            .on_action(cx.listener(|view, _: &CloseWindow, window, cx| {
                view.prepare_to_close(false, cx);
                window.remove_window();
            }))
            .on_action(cx.listener(|view, _: &ReopenTab, window, cx| view.reopen_tab(window, cx)))
            .on_action(cx.listener(|view, _: &SearchTabs, window, cx| {
                view.begin_input(popup::Popup::TabSearch, "", window, cx);
            }))
            .on_action(cx.listener(|view, _: &ShowTabOverview, window, cx| {
                view.toggle_tab_overview(window, cx);
            }))
            .on_action(cx.listener(|view, _: &NextTab, window, cx| view.cycle(false, window, cx)))
            .on_action(
                cx.listener(|view, _: &PreviousTab, window, cx| view.cycle(true, window, cx)),
            )
            .on_action(
                cx.listener(|view, _: &ToggleSidebar, window, cx| view.toggle_agent(window, cx)),
            )
            .on_action(cx.listener(|view, _: &ToggleTabRail, _, cx| view.toggle_rail(cx)))
            .on_action(cx.listener(|view, _: &BookmarkPage, _, cx| view.toggle_bookmark(cx)))
            .on_action(cx.listener(|view, _: &OpenHistory, window, cx| {
                view.open_builtin("sid://settings/history", window, cx)
            }))
            .on_action(cx.listener(|view, _: &Quit, window, cx| view.request_quit(window, cx)))
            .on_action(cx.listener(|view, _: &LassoPage, window, cx| {
                view.select_for_agent(true, window, cx)
            }))
            .on_action(
                cx.listener(|view, _: &ToggleCaretBrowsing, _, cx| view.toggle_caret_browsing(cx)),
            )
            .on_action(cx.listener(|view, _: &AskSelection, window, cx| {
                view.select_for_agent(false, window, cx)
            }))
            .on_action(cx.listener(|view, _: &FillPage, window, cx| view.fill_page(window, cx)))
            .on_action(cx.listener(|view, _: &OpenSettings, window, cx| {
                view.open_builtin("sid://settings", window, cx);
            }))
            .on_action(cx.listener(|view, _: &CopyAddress, _, cx| view.copy_address(cx)))
            .on_action(cx.listener(|view, _: &SharePage, window, cx| view.share_page(window, cx)))
            .on_action(cx.listener(|view, _: &Dismiss, window, cx| {
                if view.cancel_tab_drag(window, cx) {
                    // The tabs dragged stay where they were, and that was all Escape was for.
                } else if view.popup.is_some() {
                    view.close_popup(window, cx);
                } else if view.close_link_preview(window, cx) {
                    // The link's preview closed, and that was all Escape was for.
                } else if view.dismiss_peek(cx) {
                    // The flyout closed, and that was all Escape was for.
                } else if view.hide_find() {
                    view.focus_page(window);
                    cx.notify();
                } else if view.start_customize {
                    view.start_customize = false;
                    cx.notify();
                } else if !view.tabs.selection().is_empty() {
                    view.tabs.clear_selection();
                    cx.notify();
                } else {
                    view.command(NavigationCommand::Stop);
                }
            }))
            .on_action(cx.listener(Self::submit))
            .on_action(cx.listener(Self::site_search_shortcut))
            .on_action(
                cx.listener(|view, _: &NextSuggestion, _, cx| view.select_suggestion(true, cx)),
            )
            .on_action(
                cx.listener(|view, _: &PreviousSuggestion, _, cx| {
                    view.select_suggestion(false, cx)
                }),
            )
            .on_action(cx.listener(Self::cancel_edit))
    }
}

pub(super) fn page_overlay(
    browser: &BrowserWindow,
    popup: popup::Popup,
    width: f32,
    height: f32,
    palette: crate::lively::Palette,
    window: &Window,
    cx: &Context<BrowserWindow>,
) -> impl IntoElement {
    let menu_width = (width - 16.).clamp(1., 280.);
    let (x, y) = browser
        .popup_anchor
        .map_or((width - menu_width - 8., 94.), |point| {
            (point.x.to_f64() as f32, point.y.to_f64() as f32)
        });
    let left = x.clamp(8., (width - menu_width - 8.).max(8.));
    let top = if popup.at_pointer() { y } else { y + 24. };
    let top = top.clamp(
        4.,
        (height - if popup.at_pointer() { 370. } else { 300. }).max(4.),
    );
    div()
        .id("page-menu-overlay")
        .absolute()
        .top(px(top))
        .left(px(left))
        .w(px(menu_width))
        .max_h(px((height - top - 8.).max(30.)))
        .overflow_y_scroll()
        .child(
            browser
                .viewport
                .capture_overlay(if popup.at_pointer() { 12 } else { 20 }),
        )
        .child(popup::panel(browser, popup, palette, Some(window), cx))
}
