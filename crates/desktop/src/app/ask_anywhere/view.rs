//! The box that asks Sid from any app, drawn like Spotlight: a large field with Sid's mark, the
//! page of Sid's window the question goes to, suggestions before anything is asked, and what came
//! of the question under it, with the keys that work along the bottom.

use std::time::{Duration, Instant};

use gpui::{
    App, AppContext as _, Bounds, BoxShadow, ClipboardItem, Context, Entity, FocusHandle,
    Focusable as _, FontWeight, KeyDownEvent, Render, Task, Timer, Window,
    WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowKind, WindowOptions, div, point,
    prelude::*, px, rgb, rgba, size,
};

use super::parts::{self, SUGGESTIONS, Target};
use crate::{
    address_bar::{AddressBar, Submit},
    icons::icon,
    lively::Palette,
    locale::t,
    sidebar::Glance,
    window::BrowserWindow,
};

/// The box, and the clear margin around it that its shadow falls into.
const WIDTH: f32 = 680.;
const HEIGHT: f32 = 400.;
const MARGIN: f32 = 18.;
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
    /// The page the question goes to, read when the box opened.
    target: Option<Target>,
    /// The answer was just copied.
    copied: bool,
    palette: Palette,
    accent: u32,
    _looking: Option<Task<()>>,
}

/// Opens the box over whatever is in front, a little above the middle of the main display.
pub(super) fn open(cx: &mut App) -> gpui::Result<WindowHandle<AskBox>> {
    let target = super::target(cx).and_then(|browser| {
        browser
            .update(cx, |view, _, _| {
                view.tabs.active().map(|tab| Target {
                    title: tab.label().to_owned().into(),
                    address: tab.address.clone(),
                    icon: view.favicon(tab),
                })
            })
            .ok()
            .flatten()
    });
    let (width, height) = (WIDTH + 2. * MARGIN, HEIGHT + 2. * MARGIN);
    let origin = cx
        .primary_display()
        .map_or(point(px(240.), px(180.)), |display| {
            let area = display.bounds();
            point(
                area.origin.x + (area.size.width - px(width)) / 2.,
                area.origin.y + area.size.height * 0.18,
            )
        });
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            origin,
            size(px(width), px(height)),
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
    cx.open_window(options, |window, cx| {
        cx.new(|cx| AskBox::new(target, window, cx))
    })
}

impl AskBox {
    fn new(target: Option<Target>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input =
            cx.new(|cx| AddressBar::with_placeholder(cx, "", t("Ask Sid anything")).multiline(4));
        window.focus(&input.focus_handle(cx));
        let palette = crate::chrome::palette(crate::appearance::system_is_light(window));
        Self {
            input,
            focus: cx.focus_handle(),
            asked: None,
            note: None,
            target,
            copied: false,
            palette,
            accent: crate::chrome::accent(palette),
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
        self.copied = false;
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

    /// A suggestion was pressed: it is asked as if typed.
    fn suggest(&mut self, text: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        self.input
            .update(cx, |input, cx| input.set_text(t(text), cx));
        self.submit(window, cx);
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

    /// What is under the field: the suggestions before anything is asked, then what came of it.
    fn outcome(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let (palette, accent) = (self.palette, self.accent);
        if let Some(note) = self.note {
            return parts::status(note, "warning", palette.amber, palette).into_any_element();
        }
        let Some(asked) = &self.asked else {
            return div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .px(px(10.))
                        .pb(px(6.))
                        .text_size(px(11.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(palette.tertiary()))
                        .child(t("Try asking")),
                )
                .children(SUGGESTIONS.iter().enumerate().map(|(index, text)| {
                    let text = *text;
                    parts::suggestion(index, text, accent, palette).on_click(
                        cx.listener(move |this, _, window, cx| this.suggest(text, window, cx)),
                    )
                }))
                .into_any_element();
        };
        let open = parts::primary("ask-open", "Open in Sid", accent, palette)
            .on_click(cx.listener(|this, _, window, cx| this.open_in_sid(window, cx)));
        let actions = div().flex().gap(px(8.)).pt(px(4.)).child(open);
        match &asked.glance {
            Glance::Working(doing) => parts::working(doing.clone(), accent, palette),
            Glance::NeedsYou => div()
                .flex()
                .flex_col()
                .gap(px(14.))
                .child(parts::status(
                    "Sid needs your answer in its panel.",
                    "question",
                    palette.amber,
                    palette,
                ))
                .child(actions)
                .into_any_element(),
            Glance::Ended => div()
                .flex()
                .flex_col()
                .gap(px(14.))
                .child(parts::status(
                    "Sid stopped without an answer.",
                    "stop",
                    palette.muted,
                    palette,
                ))
                .child(actions)
                .into_any_element(),
            Glance::Answered(answer) => {
                let copied = answer.clone();
                let (glyph, label) = if self.copied {
                    ("tick", "Copied")
                } else {
                    ("copy", "Copy")
                };
                div()
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(palette.tertiary()))
                            .child(icon("check-circle-fill", 13., accent))
                            .child(t("Sid's answer")),
                    )
                    .child(
                        div()
                            .text_size(px(15.))
                            .line_height(px(23.))
                            .text_color(rgb(palette.ink))
                            .child(answer.clone()),
                    )
                    .child(
                        actions.child(parts::quiet("ask-copy", glyph, label, palette).on_click(
                            cx.listener(move |this, _, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(copied.clone()));
                                this.copied = true;
                                cx.notify();
                            }),
                        )),
                    )
                    .into_any_element()
            }
        }
    }
}

impl Render for AskBox {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (palette, accent) = (self.palette, self.accent);
        let line = parts::hairline(palette);
        let tile = div()
            .size(px(34.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(10.))
            .bg(gpui::linear_gradient(
                145.,
                gpui::linear_color_stop(rgb(accent), 0.),
                gpui::linear_color_stop(rgb(0x53d2f0), 1.),
            ))
            .shadow(palette.button_lift(accent, 0.35))
            .child(icon("sid-mark", 15., 0xffffff).h(px(15. * 100. / 82.56)));
        let header = div()
            .flex()
            .items_center()
            .gap(px(14.))
            .px(px(18.))
            .py(px(16.))
            .border_b_1()
            .border_color(line)
            .child(tile)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(19.))
                    .child(self.input.clone()),
            );
        let footer = div()
            .h(px(40.))
            .flex_none()
            .px(px(18.))
            .flex()
            .items_center()
            .gap(px(14.))
            .border_t_1()
            .border_color(line)
            .bg(rgb(if palette.dark { 0x1a1a1e } else { 0xf6f6f8 }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(parts::target_chip(self.target.as_ref(), palette)),
            )
            .child(parts::key_hint("↩", "Ask", palette))
            .child(parts::key_hint("esc", "Close", palette));
        div()
            .track_focus(&self.focus)
            .size_full()
            .p(px(MARGIN))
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
                    .rounded(px(20.))
                    .border_1()
                    .border_color(line)
                    .bg(rgb(parts::plane(palette)))
                    .shadow(lift(palette))
                    .overflow_hidden()
                    .child(header)
                    .child(
                        div()
                            .id("ask-outcome")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .px(px(12.))
                            .py(px(12.))
                            .child(div().px(px(6.)).child(self.outcome(cx))),
                    )
                    .child(footer),
            )
    }
}

/// The box floats over other apps, so its shadow is deeper than a panel's inside a window.
fn lift(palette: Palette) -> Vec<BoxShadow> {
    let shadow = |y: f32, blur: f32, alpha: u32| BoxShadow {
        color: rgba(alpha).into(),
        offset: point(px(0.), px(y)),
        blur_radius: px(blur),
        spread_radius: px(0.),
    };
    if palette.dark {
        vec![shadow(1., 2., 0x0000008c), shadow(6., 12., 0x00000080)]
    } else {
        vec![shadow(1., 2., 0x0000001a), shadow(6., 12., 0x0000002e)]
    }
}
