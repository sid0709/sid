use browser_core::NavigationCommand;
use gpui::{Context, Render, Window, div, prelude::*, rgb};

use crate::{keymap::*, tab_strip, toolbar};

use super::BrowserWindow;

impl Render for BrowserWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl gpui::IntoElement {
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
            .on_action(cx.listener(Self::submit))
            .on_action(cx.listener(Self::cancel_edit))
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(0x192029))
            .child(tab_strip::render(self, cx))
            .child(toolbar::render(self, cx))
            .child(self.viewport.render(self, cx))
    }
}
