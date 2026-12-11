//! The box that asks Sid from any app: a field for the question and, under it, what came of it.

use std::time::{Duration, Instant};

use gpui::{
    App, AppContext as _, Bounds, ClipboardItem, Context, Entity, FocusHandle, Focusable as _,
    KeyDownEvent, Render, Task, Timer, Window, WindowBackgroundAppearance, WindowBounds,
    WindowHandle, WindowKind, WindowOptions, div, point, prelude::*, px, rgb, size,
};

use crate::{
    address_bar::{AddressBar, Submit},
    lively::Palette,
    locale::t,
    sidebar::Glance,
    window::BrowserWindow,
};

const WIDTH: f32 = 600.;
const HEIGHT: f32 = 340.;
/// How often the box looks at the panel's chat while Sid works.
const LOOK_EVERY: Duration = Duration::from_millis(300);
/// A run that has not begun this long after its question was sent may still be starting.
const STARTING: Duration = Duration::from_secs(3);

/// A question sent, and what came of it so far.
struct Asked {
    browser: WindowHandle<BrowserWindow>,
    mark: usize,
    sent: Instant,
    glance: Glance,
}

pub(crate) struct AskBox {
    input: Entity<AddressBar>,
    focus: FocusHandle,
    asked: Option<Asked>,
    /// Why the question could not be sent.
    note: Option<&'static str>,
    palette: Palette,
    _looking: Option<Task<()>>,
}

/// Opens the box over whatever is in front, a little above the middle of the main display.
pub(super) fn open(cx: &mut App) -> gpui::Result<WindowHandle<AskBox>> {
    let origin = cx
        .primary_display()
        .map_or(point(px(240.), px(180.)), |display| {
            let area = display.bounds();
            point(
                area.origin.x + (area.size.width - px(WIDTH)) / 2.,
                area.origin.y + area.size.height * 0.2,
            )
        });
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            origin,
            size(px(WIDTH), px(HEIGHT)),
        ))),
        titlebar: None,
        // A panel that takes the keys without bringing Sid's windows to the front.
        focus: true,
        show: true,
        kind: WindowKind::PopUp,
        is_movable: true,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        ..Default::default()
    };
    cx.open_window(options, |window, cx| cx.new(|cx| AskBox::new(window, cx)))
}

impl AskBox {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input =
            cx.new(|cx| AddressBar::with_placeholder(cx, "", t("Ask Sid anything")).multiline(4));
        window.focus(&input.focus_handle(cx));
        Self {
            input,
            focus: cx.focus_handle(),
            asked: None,
            note: None,
            palette: crate::chrome::palette(crate::appearance::system_is_light(window)),
            _looking: None,
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let question = self.input.read(cx).text().trim().to_owned();
        if question.is_empty() {
            return;
        }
        let Some(browser) = super::target(cx) else {
            self.note = Some("Open a Sid window that uses the agent, then ask again.");
            cx.notify();
            return;
        };
        let mark = browser.update(cx, |view, window, cx| {
            let mark = view.sidebar.mark();
            view.ask_from_address(question, window, cx);
            mark
        });
        let Ok(mark) = mark else {
            return;
        };
        self.note = None;
        self.input.update(cx, |input, cx| input.set_text("", cx));
        self.asked = Some(Asked {
            browser,
            mark,
            sent: Instant::now(),
            glance: Glance::Working(None),
        });
        self._looking = Some(cx.spawn_in(window, async move |this, cx| {
            loop {
                Timer::after(LOOK_EVERY).await;
                match this.update(cx, |this, cx| this.look(cx)) {
                    Ok(false) => {}
                    _ => break,
                }
            }
        }));
        cx.notify();
    }

    /// Reads what came of the question. True when there is nothing more to wait for.
    fn look(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(asked) = &mut self.asked else {
            return true;
        };
        let mark = asked.mark;
        let glance = asked
            .browser
            .update(cx, |view, _, _| view.sidebar.glance(mark))
            .unwrap_or(Glance::Ended);
        let glance = match glance {
            Glance::Ended if asked.sent.elapsed() < STARTING => Glance::Working(None),
            glance => glance,
        };
        let done = !matches!(glance, Glance::Working(_));
        if asked.glance != glance {
            asked.glance = glance;
            cx.notify();
        }
        done
    }

    /// Brings Sid's window with the panel to the front, and closes the box.
    fn open_in_sid(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let browser = self
            .asked
            .as_ref()
            .map(|asked| asked.browser)
            .or_else(|| super::target(cx));
        cx.activate(true);
        if let Some(browser) = browser {
            let _ = browser.update(cx, |_, window, _| window.activate_window());
        }
        window.remove_window();
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key == "escape" && !event.keystroke.modifiers.modified() {
            cx.stop_propagation();
            window.remove_window();
        }
    }

    /// What came of the question, under the field.
    fn outcome(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let palette = self.palette;
        let muted = |text: &'static str| {
            div()
                .text_color(rgb(palette.muted))
                .child(t(text))
                .into_any_element()
        };
        if let Some(note) = self.note {
            return muted(note);
        }
        let Some(asked) = &self.asked else {
            return muted(
                "The question runs in the agent panel of your Sid window, which stays where it is. The answer shows here.",
            );
        };
        let open = button("ask-open", t("Open in Sid"), palette)
            .on_click(cx.listener(|this, _, window, cx| this.open_in_sid(window, cx)));
        match &asked.glance {
            Glance::Working(doing) => div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(t("Sid is working…"))
                .children(
                    doing
                        .clone()
                        .map(|doing| div().text_color(rgb(palette.muted)).truncate().child(doing)),
                )
                .into_any_element(),
            Glance::NeedsYou => div()
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(t("Sid needs your answer in its panel."))
                .child(div().flex().child(open))
                .into_any_element(),
            Glance::Ended => div()
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(t("Sid stopped without an answer."))
                .child(div().flex().child(open))
                .into_any_element(),
            Glance::Answered(answer) => {
                let copied = answer.clone();
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(div().child(answer.clone()))
                    .child(div().flex().gap(px(8.)).child(open).child(
                        button("ask-copy", t("Copy"), palette).on_click(move |_, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(copied.clone()))
                        }),
                    ))
                    .into_any_element()
            }
        }
    }
}

impl Render for AskBox {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = self.palette;
        div()
            .track_focus(&self.focus)
            .size_full()
            .p(px(6.))
            .font_family(".SystemUIFont")
            .text_size(px(14.))
            .text_color(rgb(palette.ink))
            .on_action(cx.listener(|this, _: &Submit, window, cx| this.submit(window, cx)))
            .on_key_down(
                cx.listener(|this, event: &KeyDownEvent, window, cx| this.key(event, window, cx)),
            )
            .child(
                div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .rounded(px(16.))
                    .border_1()
                    .border_color(rgb(palette.outline))
                    .bg(rgb(palette.surface))
                    .shadow(palette.panel_lift())
                    .overflow_hidden()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .px(px(16.))
                            .py(px(12.))
                            .border_b_1()
                            .border_color(rgb(palette.line))
                            .child(crate::icons::mark(18.))
                            .child(div().flex_1().min_w_0().child(self.input.clone())),
                    )
                    .child(
                        div()
                            .id("ask-outcome")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .px(px(16.))
                            .py(px(12.))
                            .child(self.outcome(cx)),
                    ),
            )
    }
}

fn button(id: &'static str, label: &'static str, palette: Palette) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .h(px(28.))
        .px(px(12.))
        .flex()
        .items_center()
        .rounded(px(8.))
        .border_1()
        .border_color(rgb(palette.outline))
        .hover(|button| button.bg(rgb(palette.wash)))
        .cursor_pointer()
        .text_size(px(13.))
        .child(label)
}
