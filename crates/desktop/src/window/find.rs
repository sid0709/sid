use std::time::Duration;

use browser_core::{NavigationCommand, TabId};
use gpui::{Context, Div, Entity, Focusable as _, Timer, Window, div, prelude::*, px, rgb};

use crate::{address_bar::AddressBar, icons::icon, lively::Palette, toolbar::round_button};

use super::BrowserWindow;

#[derive(Default)]
pub(super) struct FindState {
    tab: Option<TabId>,
    query: String,
    count: i32,
    active: i32,
    /// Where the keyboard was when the first result of this search came, written to the
    /// diagnostics log once: a search that selects a match can move the keyboard to the page.
    sampled: bool,
}

impl BrowserWindow {
    pub(crate) fn show_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.native_settings().is_some() {
            window.focus(&self.settings_search.read(cx).focus_handle(cx));
            cx.notify();
            return;
        }
        if self.shows_start_page() {
            engine_cef::diagnostic("find", "the start page has no page to search");
            return;
        }
        self.dismiss_popup();
        self.find.tab = self.tabs.active().map(|tab| tab.id);
        self.engine.focus(false);
        // A page of Chrome style is a window of its own over Sid's, and has the keyboard when the
        // key was pressed in it: Sid's window takes it back before the bar can be typed in.
        window.activate_window();
        self.find_input.update(cx, |input, cx| {
            window.focus(&input.focus_handle(cx));
            input.select_entire_address(window, cx);
        });
        self.query_find(cx);
        cx.notify();
        self.trace_find_keyboard("find bar shown", window, cx);
        // And again a moment later, to see whether the page took the keyboard back.
        cx.spawn_in(window, async move |view, cx| {
            Timer::after(Duration::from_millis(400)).await;
            let _ = view.update_in(cx, |view, window, cx| {
                if view.find.tab.is_some() {
                    view.trace_find_keyboard("400 ms later", window, cx);
                }
            });
        })
        .detach();
    }

    /// Where the keyboard is, for the diagnostics log: the find bar's input only takes typing when
    /// Sid's window is the key window and the input has the focus.
    fn trace_find_keyboard(&self, when: &str, window: &Window, cx: &Context<Self>) {
        let focused = self.find_input.read(cx).focus_handle(cx).is_focused(window);
        engine_cef::diagnostic(
            "find",
            &format!(
                "{when}: input focused={focused}, window active={}, {}",
                window.is_window_active(),
                self.engine.keyboard_state()
            ),
        );
    }

    pub(super) fn query_find(&mut self, cx: &mut Context<Self>) {
        let Some(tab) = self.find.tab else { return };
        let text = self.find_input.read(cx).text().to_owned();
        if self.find.query == text {
            return;
        }
        self.find.query = text.clone();
        self.find.count = 0;
        self.find.active = 0;
        engine_cef::diagnostic(
            "find",
            &format!("query of {} characters", text.chars().count()),
        );
        self.engine.command(
            tab,
            if text.is_empty() {
                NavigationCommand::StopFinding
            } else {
                NavigationCommand::Find {
                    text,
                    forward: true,
                    next: false,
                }
            },
        );
        cx.notify();
    }

    pub(super) fn step_find(&self, forward: bool) {
        if let Some(tab) = self.find.tab
            && !self.find.query.is_empty()
        {
            self.engine.command(
                tab,
                NavigationCommand::Find {
                    text: self.find.query.clone(),
                    forward,
                    next: true,
                },
            );
        }
    }

    pub(super) fn find_result(
        &mut self,
        tab: TabId,
        count: i32,
        active: i32,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if self.find.tab == Some(tab) && !self.find.query.is_empty() {
            engine_cef::diagnostic("find", &format!("result: {active} of {count}"));
            if count > 0 && !self.find.sampled {
                self.find.sampled = true;
                self.trace_find_keyboard("first match found", window, cx);
            }
            if count >= 0 {
                self.find.count = count;
            }
            if active >= 0 {
                self.find.active = active;
            }
            cx.notify();
        }
    }

    pub(super) fn hide_find(&mut self) -> bool {
        let Some(tab) = self.find.tab else {
            return false;
        };
        self.engine.command(tab, NavigationCommand::StopFinding);
        self.find = FindState::default();
        true
    }

    pub(super) fn find_bar(&self, palette: Palette, cx: &Context<Self>) -> Option<Div> {
        self.find.tab?;
        Some(render(&self.find, &self.find_input, palette, cx))
    }
}

fn render(
    find: &FindState,
    input: &Entity<AddressBar>,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let button = |id, glyph, enabled| {
        round_button(id, 26., palette, enabled).child(icon(glyph, 13., palette.ink))
    };
    let matches = if find.query.is_empty() {
        String::new()
    } else {
        format!("{} of {}", find.active, find.count)
    };
    let matches_found = find.count > 0;
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_end()
        .gap(px(6.))
        .px(px(10.))
        .pb(px(6.))
        .child(
            div()
                .w(px(178.))
                .rounded(px(8.))
                .border_1()
                .border_color(rgb(palette.outline))
                .bg(rgb(palette.surface))
                .px(px(8.))
                .py(px(3.))
                .child(input.clone()),
        )
        .child(
            div()
                .w(px(60.))
                .text_right()
                .text_color(rgb(palette.muted))
                .child(matches),
        )
        .child(
            button("find-previous", "back", matches_found)
                .on_click(cx.listener(|view, _, _, _| view.step_find(false))),
        )
        .child(
            button("find-next", "next", matches_found)
                .on_click(cx.listener(|view, _, _, _| view.step_find(true))),
        )
        .child(
            button("find-close", "close", true).on_click(cx.listener(|view, _, window, cx| {
                view.hide_find();
                view.focus_page(window);
                cx.notify();
            })),
        )
}
