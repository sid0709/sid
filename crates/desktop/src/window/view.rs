use browser_core::NavigationCommand;
use gpui::{Context, Div, Render, Window, div, prelude::*, px, rgb};

use crate::{
    chrome::{self, GUTTER, bookmarks, popup, tabs},
    keymap::*,
    toolbar,
};

use super::BrowserWindow;

impl Render for BrowserWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl gpui::IntoElement {
        let size = window.viewport_size();
        let width = size.width.to_f64() as f32;
        let sidebar_width = self.sidebar.width(width);
        let palette = chrome::palette(self.profile.light);
        let horizontal = self.profile.horizontal_tabs || width - sidebar_width < 622.;
        let rail_visible = !horizontal && !self.profile.hide_tabs;
        let (rail_width, moving) = if horizontal {
            (0., false)
        } else {
            self.rail.width(rail_visible)
        };
        if moving {
            window.request_animation_frame();
        }
        let page_width = width - sidebar_width - rail_width;
        let page_popup = self
            .popup
            .filter(|popup| rail_width == 0. || !popup.in_rail());
        self.key_handlers(cx)
            .size_full()
            .flex()
            .bg(chrome::canvas(palette, self.tabs.workspace()))
            .text_color(rgb(palette.ink))
            .text_size(px(13.))
            .line_height(px(17.))
            .font_family(".SystemUIFont")
            .when(rail_width > 0., |root| {
                root.child(tabs::vertical(self, rail_width, palette, window, cx))
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .when(horizontal, |column| {
                        column.child(tabs::horizontal(self, page_width, palette, window, cx))
                    })
                    .child(toolbar::render(
                        self, page_width, horizontal, rail_width, palette, window, cx,
                    ))
                    .children(bookmarks::bar(self, rail_width > 0., palette, cx))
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
                            .when_some(
                                page_popup.filter(|_| !self.shows_start_page()),
                                |page, popup| page.child(page_overlay(self, popup, palette, cx)),
                            )
                            .child(self.viewport.render(self, page_width, palette, window, cx))
                            .when_some(
                                page_popup.filter(|_| self.shows_start_page()),
                                |page, popup| {
                                    page.child(
                                        page_overlay(self, popup, palette, cx)
                                            .absolute()
                                            .top_0()
                                            .left_0()
                                            .right_0(),
                                    )
                                },
                            ),
                    ),
            )
            .child(
                self.sidebar
                    .render(sidebar_width, size.height.to_f64() as f32, cx),
            )
    }
}

impl BrowserWindow {
    fn key_handlers(&self, cx: &Context<Self>) -> Div {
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
            .on_action(cx.listener(|view, _: &NewTab, window, cx| view.new_tab(window, cx)))
            .on_action(cx.listener(|view, _: &CloseTab, window, cx| {
                if let Some(tab) = view.tabs.active() {
                    view.close(tab.id, window, cx);
                }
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
                view.toggle_popup(popup::Popup::History, window, cx)
            }))
            .on_action(cx.listener(|view, _: &CopyAddress, _, cx| view.copy_address(cx)))
            .on_action(cx.listener(|view, _: &Dismiss, window, cx| {
                if view.popup.is_some() {
                    view.close_popup(window, cx);
                } else if view.start_customize {
                    view.start_customize = false;
                    cx.notify();
                } else {
                    view.command(NavigationCommand::Stop);
                }
            }))
            .on_action(cx.listener(Self::submit))
            .on_action(cx.listener(Self::cancel_edit))
    }
}

fn page_overlay(
    browser: &BrowserWindow,
    popup: popup::Popup,
    palette: crate::lively::Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    div()
        .flex_none()
        .flex()
        .w_full()
        .pt(px(2.))
        .pb(px(6.))
        .px(px(2.))
        .justify_end()
        .when(popup.from_bookmark_bar(), |overlay| overlay.justify_start())
        .when(popup == popup::Popup::AddShortcut, |overlay| {
            overlay.justify_center()
        })
        .child(
            div()
                .w(px(280.))
                .max_w_full()
                .child(popup::panel(browser, popup, palette, cx)),
        )
}
