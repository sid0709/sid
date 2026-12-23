use agent_home::part::Part;
use gpui::{
    AnyElement, Context, Div, ExternalPaths, Render, StyleRefinement, Window, div, prelude::*, px,
    rgb,
};

use crate::{
    chrome::{self, BarLayout, GUTTER, RailMode, bookmarks, popup, rings, tabs, tabs::DraggedTab},
    toolbar,
};

#[cfg(target_os = "windows")]
use super::caption;
use super::{BrowserWindow, rail_peek::flyout_shown, task_manager};

mod banner;
mod keys;
mod overlay;
mod widths;
#[cfg(target_os = "windows")]
mod windows;

use banner::{debugging_banner, with_debugging_banner};
pub(super) use overlay::page_overlay;
use widths::Widths;

impl Render for BrowserWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl gpui::IntoElement {
        // At most twice a second; one put off is taken by the window's tick (`pages/mod.rs`).
        if self.internal_pages.render_takes_snapshot() {
            self.publish_internal_pages(cx);
        }
        // The window shows something other than the browser: a toolbar menu's panel goes.
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        if self.private_lock.locked()
            || self.web_app.is_some()
            || (self.full_agent && self.agent.is_some())
            || self.tab_overview.is_open()
        {
            self.menu_panel.sync(None, window, cx);
        }
        if self.private_lock.locked() {
            #[cfg(target_os = "windows")]
            return self.locked_screen(window, cx);
            #[cfg(not(target_os = "windows"))]
            return with_debugging_banner(self.lock_screen(cx));
        }
        if self.web_app.is_some() {
            return with_debugging_banner(self.app_view(window, cx));
        }
        if self.full_agent
            && let Some(agent) = &self.agent
        {
            // The screen is drawn in the window's theme, on the colour of its space.
            let palette = self.chrome_palette();
            // How much the person takes part, as the panel's pill has it: one setting for both views.
            let participation = crate::sidebar::full_participation(cx);
            agent.update(cx, |home, cx| {
                home.set_look(palette.dark, gpui::rgb(palette.canvas), cx);
                home.set_participation(participation, cx);
            });
            // Files dropped on Full Agent open in tabs, as on the browser's own parts, and the browser shows them.
            let agent = div()
                .size_full()
                .on_drop(cx.listener(|view, files: &ExternalPaths, window, cx| {
                    view.open_dropped_files(files.paths(), window, cx)
                }))
                .child(agent.clone());
            #[cfg(target_os = "windows")]
            return caption::below(window, palette.canvas, palette.dark, with_debugging_banner(agent));
            #[cfg(not(target_os = "windows"))]
            return with_debugging_banner(agent);
        }
        if self.tab_overview.is_open() {
            #[cfg(target_os = "windows")]
            return self.overview_screen(window, cx);
            #[cfg(not(target_os = "windows"))]
            return with_debugging_banner(self.tab_overview_view(window, cx));
        }
        #[cfg(not(target_os = "macos"))]
        if self.page_has_screen() {
            return self.page_only_view(window, cx);
        }
        #[cfg(target_os = "windows")]
        self.paint_caption(window);
        // The browser view is a part kept from the frame before while only its rings turn; they are drawn over it.
        div()
            .relative()
            .size_full()
            .child(Part::view(
                &self.browser_part,
                StyleRefinement::default().size_full(),
            ))
            .child(self.motion.clone())
            .into_any_element()
    }
}

/// Draws the browser view, its rings put in places for the motion layer (`chrome/rings.rs`).
pub(super) fn draw_browser(
    browser: &mut BrowserWindow,
    window: &mut Window,
    cx: &mut Context<BrowserWindow>,
) -> AnyElement {
    let rings = browser.rings.clone();
    rings.drawing(|| browser.browser_view(window, cx).into_any_element())
}

impl BrowserWindow {
    /// The colors of the window's chrome: the theme's, with the profile's accent and tint, and a
    /// private window's own canvas.
    pub(crate) fn chrome_palette(&self) -> crate::lively::Palette {
        let mut palette = chrome::in_space(chrome::palette(self.is_light()), self.tabs.workspace());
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
        chrome::with_surf(palette)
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
        let horizontal = self.uses_horizontal_tabs(width);
        // Where the layout changed since the part was last drawn, its tabs move to their new places.
        self.flip
            .see(horizontal, crate::chrome::flip::shape_of(&self.tabs));
        let mode = RailMode::of(&self.profile, horizontal);
        let layout = BarLayout::of(horizontal, mode);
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
        // The agent's panel on the right stands the window's whole height, beside the strip of tabs
        // and the toolbar as well as the page, which they leave the room it takes. The one on the
        // left stays under them, beside the page, since the window's buttons are there.
        let Widths {
            column: column_width,
            page: page_width,
            beside,
        } = Widths::of(
            width,
            rail_width,
            sidebar_width,
            self.profile.agent_panel_left,
        );
        let panel_beside = beside > 0.;
        #[cfg(target_os = "windows")]
        let buttons = self.make_caption_room(window, beside);
        // With the sidebar collapsed the toolbar is the window's top row, over the sidebar and
        // the page alike, so it is as wide as the window less the panel.
        let toolbar_on_top = mode.toolbar_on_top();
        let toolbar_right = width - beside;
        #[cfg(target_os = "windows")]
        let toolbar_right = toolbar_right - if horizontal { 0. } else { self.caption_clear };
        self.settle_peek(mode, window, cx);
        // The flyout is drawn while it opens, and while it closes, as well as while it is open. A
        // panel that belongs in it has it whole.
        let (peeked, peeking) = self.peek.reveal();
        let flyout = flyout_shown(mode, peeked > 0., self.popup);
        let (peeked, peeking) = match self.popup {
            Some(_) => (1., false),
            None => (peeked, peeking),
        };
        if flyout && peeking {
            window.request_animation_frame();
        }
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
        #[cfg(target_os = "windows")]
        let in_panel =
            self.menu_panel.usable() && page_popup.is_some_and(popup::Popup::in_own_window);
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        let in_panel = false;
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        {
            let menu = page_popup.filter(|_| in_panel).map(|popup| {
                #[cfg(target_os = "macos")]
                let placement = popup::toolbar::placement(self, popup, toolbar_right, layout);
                #[cfg(target_os = "windows")]
                let placement = overlay::panel_placement(self, popup, width, toolbar_right, layout);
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
            .bg(rgb(palette.canvas))
            .text_color(rgb(palette.ink))
            .text_size(px(13.))
            .line_height(px(17.))
            .font_family(design_tokens::text::FAMILY);
        #[cfg(target_os = "windows")]
        let root = root.pt(px(buttons.hidden));
        let panel_left = (sidebar_width > 0. && self.profile.agent_panel_left).then(|| {
            self.sidebar
                .render(self, sidebar_width, sidebar_expanded, true, window, cx)
        });
        let panel_right = panel_beside.then(|| {
            self.sidebar
                .render(self, sidebar_width, sidebar_expanded, false, window, cx)
        });
        #[cfg(target_os = "windows")]
        let panel_right = panel_right.map(|p| caption::under_buttons(buttons.height, sidebar_width, p));
        let root = if toolbar_on_top {
            root.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(toolbar::render(
                        self,
                        column_width + rail_width,
                        layout,
                        rail_width,
                        palette,
                        window,
                        cx,
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .flex()
                            .child(tabs::collapsed(self, palette, cx))
                            .child(self.page_column(
                                (column_width, page_width),
                                layout,
                                false,
                                rail_width,
                                (panel_left, panel_beside),
                                palette,
                                window,
                                cx,
                            )),
                    ),
            )
        } else {
            root.when(rail_width > 0., |root| {
                root.child(tabs::vertical(self, rail_width, palette, window, cx))
            })
            .child(self.page_column(
                (column_width, page_width),
                layout,
                true,
                rail_width,
                (panel_left, panel_beside),
                palette,
                window,
                cx,
            ))
        }
        .children(panel_right);
        root.when_some(preview, |root, preview| {
            root.child(gpui::deferred(preview).with_priority(2))
        })
        .when(flyout, |root| {
            let height = size.height.to_f64() as f32;
            let flyout = rings::in_layer(1, || tabs::flyout(self, palette, peeked, height, cx));
            #[cfg(target_os = "windows")]
            let flyout = caption::lowered(self.top_edge, flyout);
            root.child(gpui::deferred(flyout).with_priority(1))
        })
        .child(super::tab_transfer::tear_off_listener(cx.weak_entity()))
        .child(self.layout_follower(cx))
        .when_some(self.split_drop_zone(palette), |root, zone| {
            root.child(gpui::deferred(zone).with_priority(1))
        })
        .when_some(page_popup, |root, popup| {
            #[cfg(target_os = "windows")]
            if in_panel && !popup.toolbar_menu() && !popup.composer() {
                return root.child(self.pointer_menu_press(popup, width, cx));
            }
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
                    popup::toolbar::press_outside(self, popup, toolbar_right, layout, cx)
                        .into_any_element()
                } else if popup.toolbar_menu() {
                    popup::toolbar::overlay(
                        self,
                        popup,
                        toolbar_right,
                        size.height.to_f64() as f32,
                        layout,
                        palette,
                        cx,
                    )
                    .into_any_element()
                } else if popup == popup::Popup::CommandBar {
                    popup::command_bar::overlay(
                        self,
                        (width, size.height.to_f64() as f32),
                        palette,
                        cx,
                    )
                    .into_any_element()
                } else if popup == popup::Popup::TaskManager {
                    task_manager::dialog(self, (width, size.height.to_f64() as f32), palette, cx)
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

    /// What is beside the sidebar of tabs: the strip of tabs across the top when the tabs are
    /// there, the toolbar unless it runs over the sidebar, the bars, and under them the page with
    /// the agent's panel at its left side if it is there (the one on the right is the window's own
    /// height: `panel_beside` says it is, and the page leaves the room round its card). `widths`
    /// are the column's, which the strip and the toolbar run across, and the page's.
    #[allow(clippy::too_many_arguments)]
    fn page_column(
        &mut self,
        (column_width, page_width): (f32, f32),
        layout: BarLayout,
        toolbar_here: bool,
        rail_width: f32,
        (panel_left, panel_beside): (Option<Div>, bool),
        palette: crate::lively::Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let strip = layout == BarLayout::Strip;
        // The canvas leaves 2 px between the toolbar and the page when the strip of tabs is above
        // it. The agent's panel stands as high as the page does.
        let top = match layout {
            BarLayout::Strip => 2.,
            BarLayout::Side | BarLayout::Row => 0.,
        };
        // The box of the agent's panel on the left reaches past its card by the room round it, as
        // high as the page begins less that room, and as low as the page ends. The one on the
        // right is the window's height, and the room round its card is the gap to the page.
        let has_right = panel_beside;
        let box_top = px(top) - design_tokens::agent::ROOM;
        let box_bottom = px(GUTTER) - design_tokens::agent::ROOM;
        // The page stands on the sidebar's edge when the sidebar is expanded, a hair from a
        // collapsed one, and a gutter from the window's edge when it has none. The room round the
        // panel's card is the gap between the card and the page.
        let left = if panel_left.is_some() {
            0.
        } else {
            match layout {
                BarLayout::Side => 0.,
                _ if rail_width > 0. => 4.,
                _ => GUTTER,
            }
        };
        // Under the strip of tabs, the toolbar, the bars and the page are on the surface the active
        // tab flares into: the window's frame, mixed toward white.
        let surface = div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .when(strip, |plane| plane.bg(rgb(palette.surf)))
            .when(toolbar_here, |column| {
                column.child(toolbar::render(
                    self,
                    column_width,
                    layout,
                    rail_width,
                    palette,
                    window,
                    cx,
                ))
            })
            // The bookmarks are the second row, under the toolbar's, whatever is beside them.
            .children(bookmarks::bar(self, rail_width > 0., palette, cx))
            .children(debugging_banner())
            .children(self.tor_bar(palette, cx))
            .children(self.find_bar(palette, cx))
            .children(self.https_fallback_bar(palette, cx))
            .children(self.control_bar_shown(palette, cx))
            .children(self.fill_bar(palette, cx))
            .children(self.sign_in_bar(palette, cx))
            .children(self.received_tab_bar(palette, cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .children(panel_left.map(|panel| panel.mt(box_top).mb(box_bottom)))
                    .child(
                        div()
                            .relative()
                            .ml(px(left))
                            .mr(px(if has_right { 0. } else { GUTTER }))
                            .mb(px(GUTTER))
                            .mt(px(top))
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .flex()
                            .flex_col()
                            .child(self.viewport.render(self, page_width, palette, window, cx))
                            .children(self.link_preview_modal(palette, cx)),
                    ),
            );
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .when(strip, |column| {
                #[cfg(target_os = "windows")]
                return column.child(self.strip_beside_buttons(column_width, palette, window, cx));
                #[cfg(not(target_os = "windows"))]
                column.child(tabs::horizontal(self, column_width, palette, window, cx))
            })
            .child(surface)
    }
}
