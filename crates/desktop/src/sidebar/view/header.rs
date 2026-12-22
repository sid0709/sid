//! The panel's header, as the canvas draws it: the agent's mark, its name with what it sees or
//! does under it, and the buttons. ⋯ holds what the canvas has no place for (`more.rs`).

use std::{cell::Cell, rc::Rc, time::Duration};

use design_tokens::{Fills, Tokens, agent};
use engine_cef::OverlayRect;
use gpui::{
    AnyElement, Context, Div, FontWeight, Rgba, SharedString, Stateful, Window, div, prelude::*, px,
};

use super::super::{Entry, Sidebar};
use super::spend::{SpendShown, spend_chip};
use crate::{
    agent_settings::{
        AgentHub,
        spend::{ACTIVITY, CREDITS},
    },
    chrome::{
        KeepsPress, drag_handle,
        popup::{Openers, Popup},
    },
    hint::hint,
    icons::icon,
    lively::Palette,
    locale::t,
    window::BrowserWindow,
};

impl Sidebar {
    pub(super) fn header(
        &self,
        browser: &BrowserWindow,
        palette: Palette,
        cx: &Context<BrowserWindow>,
    ) -> Div {
        let (line, color) = self.says(browser, Tokens::of(palette.dark));
        // What the OpenRouter key spent: asked again a moment after a task ends, else every two
        // minutes while the panel is drawn.
        let hub = cx.global::<AgentHub>();
        if self.spend_due.take() {
            hub.refresh_spend(true, Duration::from_secs(4));
        } else {
            hub.refresh_spend(false, Duration::ZERO);
        }
        let spend = SpendShown {
            spend: hub.spend(),
            credit: hub.credit(),
            balance: hub.settings().show_balance,
        };
        let money = spend.words().map(|(words, out)| {
            // With no money left, a press goes where credit is bought.
            let page = if out { CREDITS } else { ACTIVITY };
            spend_chip(&spend, words, out, self.chat_cost(), browser, palette)
                .on_click(cx.listener(move |browser, _, window, cx| {
                    browser.open_url(page.into(), true, window, cx);
                }))
                .into_any_element()
        });
        let header = Header {
            line,
            color,
            money,
            open: browser.popup == Some(Popup::SidMore) || self.history_open,
            openers: &browser.popup_openers,
            hints: browser
                .popup
                .is_none()
                .then(|| browser.viewport.overlay_cell()),
        };
        header.draw(
            palette,
            cx,
            |browser: &mut BrowserWindow, press, window, cx| match press {
                Press::More => browser.toggle_more(window, cx),
                Press::FullAgent => browser.show_full_agent(window, cx),
                Press::Close => browser.toggle_agent(window, cx),
            },
        )
    }

    /// What the tasks of the chat on screen cost, as their runs counted it.
    fn chat_cost(&self) -> f64 {
        self.transcript
            .iter()
            .map(|entry| match entry {
                Entry::Took { cost, .. } => *cost,
                _ => 0.,
            })
            .sum()
    }

    /// The line under the agent's name, and its colour: what a run is doing, or what it is held up
    /// by, or else what the agent sees.
    fn says(&self, browser: &BrowserWindow, tokens: Tokens) -> (SharedString, Rgba) {
        if self.has_run() {
            // The count of the task, as it runs, beside "Working". The other words are long, and
            // the count is at the end of the chat besides.
            return if self.waiting {
                (t("Needs your input").into(), tokens.waiting)
            } else if let Some(status) = &self.status {
                (status.clone().into(), tokens.waiting)
            } else {
                let working = match self.count() {
                    Some(count) => format!("{} · {count}", t("Working")),
                    None => t("Working").to_owned(),
                };
                (working.into(), tokens.ink_secondary)
            };
        }
        // The start page has no title of its own to say.
        let sees = match browser
            .tabs
            .active()
            .filter(|tab| tab.address != browser_core::NEW_TAB)
            .map(|tab| tab.label().trim())
        {
            Some(title) if !title.is_empty() => format!("{} {title}", t("Sees")),
            _ => t("Sees this tab").to_owned(),
        };
        (sees.into(), tokens.ink_secondary)
    }
}

/// What the header is drawn from.
struct Header<'a> {
    /// The line under the agent's name, and its colour.
    line: SharedString,
    color: Rgba,
    /// The chip about the OpenRouter key, while there is something to say of it.
    money: Option<AnyElement>,
    /// Something hangs from ⋯.
    open: bool,
    /// Where ⋯ says it is drawn.
    openers: &'a Openers,
    /// The opening of the page that the buttons' hints cut; none while a menu is open.
    hints: Option<Rc<Cell<Option<OverlayRect>>>>,
}

/// A button of the header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Press {
    /// ⋯, for what has no button here (`more.rs`).
    More,
    /// The panel as big as the window: the Full Agent, where the runs go on as they are.
    FullAgent,
    Close,
}

impl Header<'_> {
    /// The header, which does `act` for the button that is pressed. It takes the window by a press, as the title bar of
    /// a window does: the mark, the name and what is said under it, and the room round them and between the buttons.
    /// The buttons keep their presses.
    fn draw<V: 'static>(
        self,
        palette: Palette,
        cx: &Context<V>,
        act: impl Fn(&mut V, Press, &mut Window, &mut Context<V>) + Clone + 'static,
    ) -> Div {
        let button = |press: Press, id, glyph, size, help| {
            let act = act.clone();
            button(id, glyph, size, palette)
                .when_some(self.hints.clone(), |button, opening| {
                    button.tooltip(hint(t(help), opening, palette.dark))
                })
                .debug_selector(move || format!("header {press:?}"))
                .on_click(cx.listener(move |view, _, window, cx| act(view, press, window, cx)))
        };
        drag_handle()
            .h(agent::HEADER_HEIGHT)
            .flex_none()
            .flex()
            .items_center()
            .gap(agent::HEADER_GAP)
            .pl(agent::HEADER_PAD_LEFT)
            .pr(agent::HEADER_PAD_RIGHT)
            .debug_selector(|| "header".into())
            .child(
                div()
                    .flex_none()
                    .debug_selector(|| "header mark".into())
                    .child(design_ui::agent_mark(agent::MARK)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .debug_selector(|| "header words".into())
                    .child(
                        div()
                            .text_size(px(14.))
                            .line_height(px(18.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(t("Agent")),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .text_color(self.color)
                            .child(self.line),
                    ),
            )
            .children(self.money)
            .child(
                button(Press::More, "sid-more", "more", 16., "More")
                    .relative()
                    .when(self.open, |button| {
                        button.bg(Tokens::of(palette.dark).fill_hover)
                    })
                    .child(self.openers.mark(Popup::SidMore)),
            )
            .child(button(
                Press::FullAgent,
                "sid-full-agent",
                "expand",
                16.,
                "Full Agent mode",
            ))
            .child(button(Press::Close, "sid-hide", "close", 14., "Close"))
    }
}

/// A button of the header: 32 px, with its corners a little rounder than a third of it.
fn button(id: &'static str, glyph: &'static str, size: f32, palette: Palette) -> Stateful<Div> {
    let fills = Fills::of(palette.dark);
    div()
        .id(id)
        .flex_none()
        .size(agent::BUTTON)
        .flex()
        .items_center()
        .justify_center()
        .rounded(agent::BUTTON_RADIUS)
        .cursor_pointer()
        .hover(move |style| style.bg(fills.ghost))
        .child(icon(glyph, size, palette.icon))
        .keeps_press()
}

#[cfg(test)]
mod tests {
    use gpui::{Entity, TestAppContext, VisualTestContext};

    use super::{
        super::stage::{Stage, measured, place, press, staged},
        *,
    };
    use crate::{lively::LIGHT, locale::testing::drawn_in};

    /// The header of a panel 400 wide that says `line`, with a chip `money` wide.
    fn header<'a>(
        app: &'a mut TestAppContext,
        line: &'static str,
        money: Option<f32>,
        openers: &Openers,
    ) -> (Entity<Stage<Press>>, &'a mut VisualTestContext) {
        let openers = openers.clone();
        staged(app, 400., move |_, cx| {
            let header = Header {
                line: line.into(),
                color: Tokens::of(false).ink_secondary,
                money: money.map(|width| {
                    div()
                        .flex_none()
                        .w(px(width))
                        .h(px(24.))
                        .debug_selector(|| "money".into())
                        .into_any_element()
                }),
                open: false,
                openers: &openers,
                hints: None,
            };
            header
                .draw(LIGHT, cx, |stage: &mut Stage<Press>, button, _, _| {
                    stage.pressed.push(button)
                })
                .into_any_element()
        })
    }

    #[test]
    fn the_header_has_the_measures_of_the_canvas() {
        let mut app = TestAppContext::single();
        let openers = Openers::default();
        let (_, cx) = header(&mut app, "Sees a page", None, &openers);
        assert_eq!(measured(cx, "header"), [0., 0., 400., 52.]);
        assert_eq!(measured(cx, "header mark"), [14., 12., 28., 28.]);
        // The name on 18 and the line under it on 16, in the middle of the header.
        assert_eq!(measured(cx, "header words"), [52., 9., 214., 34.]);
        for (button, left) in [
            ("header More", 276.),
            ("header FullAgent", 318.),
            ("header Close", 360.),
        ] {
            assert_eq!(measured(cx, button), [left, 10., 32., 32.], "{button}");
        }
        // The menu that hangs from ⋯ leaves a press on it to the button.
        let more = place(cx, "header More").center();
        assert!(openers.on(Popup::SidMore, more));
        assert!(!openers.on(Popup::SidMore, place(cx, "header Close").center()));
    }

    #[test]
    fn a_long_title_and_the_money_leave_the_buttons_where_they_are() {
        let mut app = TestAppContext::single();
        let title =
            "Sees a page whose title goes on for much longer than any header has the room to say";
        let (_, cx) = header(&mut app, title, Some(66.), &Openers::default());
        assert_eq!(measured(cx, "header words"), [52., 9., 138., 34.]);
        assert_eq!(measured(cx, "money"), [200., 14., 66., 24.]);
        assert_eq!(measured(cx, "header More")[0], 276.);
        assert_eq!(measured(cx, "header Close")[0], 360.);
    }

    #[test]
    fn each_button_is_pressed_for_itself() {
        let mut app = TestAppContext::single();
        let (stage, cx) = header(&mut app, "Sees a page", None, &Openers::default());
        for button in ["header More", "header FullAgent", "header Close"] {
            press(cx, button);
        }
        stage.read_with(cx, |stage, _| {
            assert_eq!(stage.pressed, [Press::More, Press::FullAgent, Press::Close]);
        });
    }

    #[test]
    fn the_buttons_are_named_in_korean() {
        let (said, untold) = drawn_in(true, || ["More", "Full Agent mode", "Close"].map(t));
        assert!(untold.is_empty(), "no Korean for {untold:?}");
        assert_eq!(said, ["더보기", "풀 에이전트 모드", "닫기"]);
    }
}
