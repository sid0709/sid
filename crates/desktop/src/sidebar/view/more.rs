//! What hangs from ⋯ in the panel's header: the menu of what has no button there, and the list of earlier chats, which
//! opens in the menu's place. Both are drawn in the panel, so they cover no page. The menu is one of the window's
//! popups all the same: whatever closes those closes it, a run that begins or a tab that is changed among them.

use design_tokens::{Tokens, agent, menu, popup as measure, shadow};
use gpui::{Context, Focusable as _, MouseDownEvent, Stateful, Window, div, prelude::*, px};

use super::super::{Sidebar, composer::tip, copy::copy_chat_button, tools::SideTool};
use crate::{
    chrome::{
        KeepsPress,
        popup::{Popup, look},
    },
    icons::icon,
    lively::Palette,
    locale::t,
    window::BrowserWindow,
};

/// How wide the list of earlier chats is.
const CHATS_WIDTH: f32 = 260.;

/// The mark on a row of the list whose last task did not come to its end: it opens the chat and takes the task up again.
fn continue_chat_button(
    index: usize,
    id: String,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<gpui::Div> {
    div()
        .id(("sid-old-continue", index))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .size(px(24.))
        .rounded(px(8.))
        .cursor_pointer()
        .hover(move |style| style.bg(Tokens::of(palette.dark).hover_ghost))
        .child(icon("play", 13., palette.ink))
        .keeps_press()
        .tooltip(tip(t("Continue this task"), palette))
        .debug_selector(|| "continue chat".into())
        .on_click(cx.listener(move |browser, _, window, cx| {
            // The row under the mark opens the chat without going on with it.
            cx.stop_propagation();
            browser.sidebar.take_up(&id);
            browser.continue_task(window, cx);
        }))
}

/// A row of the menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Row {
    NewChat,
    EarlierChats,
    History,
    Runs,
    Logs,
}

impl Row {
    /// Its icon, and what it is called.
    fn face(self) -> (&'static str, &'static str) {
        match self {
            Self::NewChat => ("compose", "New chat"),
            Self::EarlierChats => ("tab-chat", "Earlier chats"),
            Self::History => ("history", "History"),
            Self::Runs => ("tab-runs", "Runs"),
            Self::Logs => ("download-circle", "Download logs"),
        }
    }
}

/// The rows of the menu, in their groups. A chat is not left for another while its run is on. What went wrong is most
/// often looked for while a run is on or just after it failed, so the logs can be taken at any time.
fn groups(running: bool) -> Vec<&'static [Row]> {
    let mut groups: Vec<&[Row]> = vec![&[Row::History, Row::Runs], &[Row::Logs]];
    if !running {
        groups.insert(0, &[Row::NewChat, Row::EarlierChats]);
    }
    groups
}

/// A card at the foot of the header, `width` wide, on the ring and the shadows of a menu.
fn hanging(id: &'static str, width: f32, palette: Palette) -> Stateful<gpui::Div> {
    let tokens = Tokens::of(palette.dark);
    div()
        .id(id)
        .absolute()
        .right(px(8.))
        .top(agent::HEADER_HEIGHT - px(4.))
        .w(px(width))
        .flex()
        .flex_col()
        .p(measure::PAD)
        .rounded(px(measure::MENU_RADIUS))
        .bg(tokens.card)
        .shadow(shadow(tokens.pop_edge))
        // The header and the tabs of the tools are under it, and a press on it is not for them.
        .occlude()
        .keeps_press()
}

/// The menu, which does `act` for the row that is pressed.
fn more<V: 'static>(
    running: bool,
    palette: Palette,
    cx: &Context<V>,
    act: impl Fn(&mut V, Row, &mut Window, &mut Context<V>) + Clone + 'static,
) -> Stateful<gpui::Div> {
    let mut card = hanging("sid-more-menu", measure::MENU_WIDTH, palette);
    for (place, group) in groups(running).into_iter().enumerate() {
        if place > 0 {
            card = card.child(look::separator(palette));
        }
        for &row in group {
            let (glyph, name) = row.face();
            let act = act.clone();
            card = card.child(
                look::row(("sid-more", row as usize), glyph, t(name), palette)
                    .debug_selector(move || format!("more {row:?}"))
                    .on_click(cx.listener(move |view, _, window, cx| act(view, row, window, cx))),
            );
        }
    }
    card
}

/// A press outside what hangs from ⋯ closes it. One on ⋯ is that button's click, which closes it too.
fn press_outside(
    browser: &mut BrowserWindow,
    event: &MouseDownEvent,
    window: &mut Window,
    cx: &mut Context<BrowserWindow>,
) {
    if !browser.popup_openers.on(Popup::SidMore, event.position) {
        browser.close_more(window, cx);
    }
}

impl Sidebar {
    pub(super) fn more_menu(
        &self,
        palette: Palette,
        cx: &Context<BrowserWindow>,
    ) -> impl IntoElement + use<> {
        more(self.has_run(), palette, cx, BrowserWindow::pick_more)
            .on_mouse_down_out(cx.listener(press_outside))
    }

    /// The earlier chats, to go on with one or to copy what it began with.
    pub(super) fn history_menu(
        &self,
        palette: Palette,
        cx: &Context<BrowserWindow>,
    ) -> impl IntoElement + use<> {
        let tokens = Tokens::of(palette.dark);
        hanging("sid-chat-history", CHATS_WIDTH, palette)
            .max_h(menu::LIST_MAX_HEIGHT)
            .overflow_y_scroll()
            .when(self.history.is_empty(), |list| {
                list.child(
                    look::frame("sid-no-chats")
                        .text_color(tokens.ink_secondary)
                        .child(t("No previous chats")),
                )
            })
            .children(self.history.iter().enumerate().map(|(index, chat)| {
                let id = chat.id.clone();
                look::actionable(look::frame(("sid-old-chat", index)), palette)
                    // The room over and under the button that copies is beside it too.
                    .pr(px(5.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(chat.title.clone()),
                    )
                    .when(chat.unfinished, |row| {
                        row.child(continue_chat_button(index, chat.id.clone(), palette, cx))
                    })
                    .child(copy_chat_button(
                        index,
                        self.copied_chat(index),
                        palette,
                        cx,
                    ))
                    .on_click(cx.listener(move |browser, _, window, cx| {
                        browser.sidebar.take_up(&id);
                        window.focus(&browser.sidebar.input.read(cx).focus_handle(cx));
                        cx.notify();
                    }))
            }))
            .on_mouse_down_out(cx.listener(press_outside))
    }

    /// What a row of the menu does to the panel.
    fn pick_more(&mut self, row: Row) {
        match row {
            Row::NewChat => {
                self.new_chat();
                self.show_tool(SideTool::Chat);
            }
            Row::EarlierChats => {
                self.refresh_history();
                self.history_open = true;
            }
            Row::History => self.show_tool(SideTool::History),
            Row::Runs => self.show_tool(SideTool::Runs),
            Row::Logs => {}
        }
    }

    /// Goes on with the earlier chat `id`, in front of whatever tool the panel shows.
    fn take_up(&mut self, id: &str) {
        self.restore_chat(id);
        self.show_tool(SideTool::Chat);
    }

    /// Something hangs from ⋯ that is not one of the window's popups: the list of earlier chats.
    pub(crate) fn lists_chats(&self) -> bool {
        self.history_open
    }
}

impl BrowserWindow {
    /// Opens the menu behind ⋯, or closes what hangs from there.
    pub(super) fn toggle_more(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.popup == Some(Popup::SidMore) || self.sidebar.history_open {
            self.close_more(window, cx);
            return;
        }
        self.dismiss_popup();
        self.popup = Some(Popup::SidMore);
        self.engine.focus(false);
        window.focus(&self.page_focus);
        cx.notify();
    }

    /// Closes the menu behind ⋯, or the list that took its place.
    pub(crate) fn close_more(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar.history_open = false;
        self.close_popup(window, cx);
    }

    fn pick_more(&mut self, row: Row, window: &mut Window, cx: &mut Context<Self>) {
        match row {
            // The keyboard goes to the field, or stays with the window, for Escape to close the list.
            Row::NewChat | Row::EarlierChats => self.dismiss_popup(),
            Row::History | Row::Runs | Row::Logs => self.close_popup(window, cx),
        }
        self.sidebar.pick_more(row);
        match row {
            Row::NewChat => {
                self.sidebar
                    .input
                    .update(cx, |input, cx| input.set_text("", cx));
                window.focus(&self.sidebar.input.read(cx).focus_handle(cx));
            }
            Row::Logs => self.download_agent_logs(cx),
            Row::EarlierChats | Row::History | Row::Runs => {}
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Entity, TestAppContext, VisualTestContext};

    use super::{
        super::{
            super::Entry,
            stage::{Stage, measured, press, staged},
        },
        *,
    };
    use crate::{lively::LIGHT, locale::testing::drawn_in};

    /// The menu over a panel 400 wide that notes a press of its own, as the header and the tabs of the tools do.
    fn menu_over_the_panel(
        app: &mut TestAppContext,
        running: bool,
    ) -> (Entity<Stage<Option<Row>>>, &mut VisualTestContext) {
        staged(app, 400., move |_, cx| {
            div()
                .id("panel")
                .relative()
                .w_full()
                .h(px(600.))
                .on_click(
                    cx.listener(|stage: &mut Stage<Option<Row>>, _, _, _| stage.pressed.push(None)),
                )
                .child(
                    more(
                        running,
                        LIGHT,
                        cx,
                        |stage: &mut Stage<Option<Row>>, row, _, _| stage.pressed.push(Some(row)),
                    )
                    .debug_selector(|| "menu".into()),
                )
                .into_any_element()
        })
    }

    #[test]
    fn a_chat_is_left_for_another_only_while_no_run_is_on() {
        let whole: [&[Row]; 3] = [
            &[Row::NewChat, Row::EarlierChats],
            &[Row::History, Row::Runs],
            &[Row::Logs],
        ];
        assert_eq!(groups(false), whole);
        assert_eq!(groups(true), whole[1..]);
    }

    #[test]
    fn the_menu_has_the_measures_of_a_menu_of_the_canvas() {
        let mut app = TestAppContext::single();
        let (_, cx) = menu_over_the_panel(&mut app, false);
        // Five rows of 34 and two lines of 1 with 4 over and under each, in 6 all round.
        assert_eq!(measured(cx, "menu"), [152., 48., 240., 200.]);
        assert_eq!(measured(cx, "more NewChat"), [158., 54., 228., 34.]);
        assert_eq!(measured(cx, "more EarlierChats"), [158., 88., 228., 34.]);
        assert_eq!(measured(cx, "more History"), [158., 131., 228., 34.]);
        assert_eq!(measured(cx, "more Logs"), [158., 208., 228., 34.]);
    }

    #[test]
    fn a_press_on_a_row_is_that_rows_and_reaches_nothing_under_the_menu() {
        let mut app = TestAppContext::single();
        let (stage, cx) = menu_over_the_panel(&mut app, false);
        for row in [
            "more NewChat",
            "more EarlierChats",
            "more History",
            "more Runs",
            "more Logs",
        ] {
            press(cx, row);
        }
        stage.read_with(cx, |stage, _| {
            let rows = [
                Row::NewChat,
                Row::EarlierChats,
                Row::History,
                Row::Runs,
                Row::Logs,
            ];
            assert_eq!(stage.pressed, rows.map(Some));
        });
    }

    #[test]
    fn a_row_does_to_the_panel_what_its_button_did() {
        TestAppContext::single().update(|cx| {
            let mut panel = Sidebar::new(cx);
            panel.append(Entry::User("Look at this page".into()));
            for (row, tool) in [
                (Row::History, SideTool::History),
                (Row::Runs, SideTool::Runs),
            ] {
                panel.pick_more(row);
                assert!(panel.tool == tool && !panel.history_open);
            }
            // The logs are taken by the window, and leave the panel as it is.
            panel.pick_more(Row::Logs);
            assert!(panel.tool == SideTool::Runs && !panel.history_open);
            assert_eq!(panel.transcript.len(), 1);

            panel.pick_more(Row::EarlierChats);
            assert!(panel.lists_chats() && panel.transcript.len() == 1);
            // A new chat is seen, whatever tool the panel showed.
            panel.pick_more(Row::NewChat);
            assert!(panel.transcript.is_empty() && !panel.lists_chats());
            assert!(panel.tool == SideTool::Chat);
        });
    }

    #[test]
    fn the_rows_are_named_in_korean() {
        let (said, untold) = drawn_in(true, || {
            groups(false)
                .into_iter()
                .flatten()
                .map(|row| t(row.face().1))
                .collect::<Vec<_>>()
        });
        assert!(untold.is_empty(), "no Korean for {untold:?}");
        assert_eq!(
            said,
            [
                "새 대화",
                "이전 대화",
                "방문 기록",
                "실행 기록",
                "로그 내려받기"
            ]
        );
    }
}
