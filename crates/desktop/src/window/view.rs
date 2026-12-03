use browser_core::NavigationCommand;
use gpui::{Context, Render, Window, div, prelude::*, rgb};

use crate::{keymap::*, lively::LIGHT, tab_strip, toolbar};

use super::BrowserWindow;

impl Render for BrowserWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl gpui::IntoElement {
        let size = window.viewport_size();
        let width = size.width.to_f64() as f32;
        let sidebar_width = self.sidebar.width(width);
        let compact = width - sidebar_width < 720.;
        div()
            .key_context("Browser")
            .on_action(cx.listener(|this, _: &Back, _, _| this.command(NavigationCommand::Back)))
            .on_action(
                cx.listener(|this, _: &Forward, _, _| this.command(NavigationCommand::Forward)),
            )
            .on_action(
                cx.listener(|this, _: &Refresh, _, _| this.command(NavigationCommand::Reload)),
            )
            .on_action(
                cx.listener(|this, _: &FocusAddress, window, cx| this.focus_address(window, cx)),
            )
            .on_action(cx.listener(|this, _: &NewTab, window, cx| this.new_tab(window, cx)))
            .on_action(cx.listener(|this, _: &CloseTab, window, cx| {
                if let Some(tab) = this.tabs.active() {
                    this.close(tab.id, window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &NextTab, window, cx| this.cycle(false, window, cx)))
            .on_action(
                cx.listener(|this, _: &PreviousTab, window, cx| this.cycle(true, window, cx)),
            )
            .on_action(cx.listener(|this, _: &ToggleSidebar, _, cx| {
                this.sidebar.toggle();
                cx.notify();
            }))
            .on_action(cx.listener(Self::submit))
            .on_action(cx.listener(Self::cancel_edit))
            .size_full()
            .flex()
            .bg(rgb(LIGHT.canvas))
            .text_color(rgb(LIGHT.ink))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .child(tab_strip::render(self, cx))
                    .child(toolbar::render(self, compact, cx))
                    .child(toolbar::bookmarks())
                    .child(
                        div()
                            .ml(gpui::px(8.))
                            .mr(gpui::px(if self.sidebar.open { 0. } else { 8. }))
                            .mb(gpui::px(8.))
                            .flex_1()
                            .min_h_0()
                            .flex()
                            .flex_col()
                            .child(self.viewport.render(self, cx)),
                    ),
            )
            .child(
                self.sidebar
                    .render(sidebar_width, size.height.to_f64() as f32, cx),
            )
    }
}
