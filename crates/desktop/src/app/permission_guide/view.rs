//! The guide's card: Sid's icon to drag into System Settings' list, what the list is and why Sid asks, and, once System
//! Settings took Sid, what is left to do. Drawn from the design tokens in the system's appearance, as System Settings
//! under it is.

use std::{
    path::PathBuf,
    sync::{Arc, OnceLock},
    time::Duration,
};

use design_tokens::{Tokens, radius, shadow, text};
use design_ui::{Button, IconButton, Ui, icon, reduced_motion};
use gpui::{
    AnimationExt as _, AnyElement, App, Context, CursorStyle, Image, ImageFormat, MouseButton,
    MouseDownEvent, MouseMoveEvent, Pixels, Point, Render, SharedString, Transformation, Window,
    WindowAppearance, div, img, point, prelude::*, px,
};

use super::{Ask, place};
use crate::locale::t;

/// How far the pointer goes with the button down before a press becomes a drag.
const DRAG_START: f32 = 3.;
/// Sid's icon as the list will show it: the bundle's own, the light one.
const ICON: &[u8] = include_bytes!("../../../../../assets/icon/AppIcon-128.png");
/// The row that carries Sid, and the row that says it was taken.
const ROW_HEIGHT: f32 = 56.;
const GAP: f32 = 10.;
const PAD: f32 = 14.;

pub(crate) struct GuideView {
    ask: Ask,
    bundle: PathBuf,
    /// System Settings took Sid: what is left is said.
    dropped: bool,
    /// Where the main button went down on Sid's row, until it is up or the press became a drag.
    press: Option<Point<Pixels>>,
}

impl GuideView {
    pub(super) fn new(
        ask: Ask,
        bundle: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe_window_appearance(window, |_, _, cx| cx.notify())
            .detach();
        Self {
            ask,
            bundle,
            dropped: false,
            press: None,
        }
    }

    /// Asks again, perhaps for another reason: the guide starts over.
    pub(super) fn ask(&mut self, ask: Ask, cx: &mut Context<Self>) {
        self.ask = ask;
        self.dropped = false;
        self.press = None;
        cx.notify();
    }

    /// A drag ended: when System Settings took Sid, the card says what is left.
    pub(super) fn drag_ended(&mut self, taken: bool, cx: &mut Context<Self>) {
        if taken && !self.dropped {
            self.dropped = true;
            cx.notify();
        }
    }

    /// Whether the card says what is left, System Settings having taken Sid.
    #[cfg(test)]
    pub(super) fn is_done(&self) -> bool {
        self.dropped
    }

    fn moved(&mut self, event: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(at) = self.press else {
            return;
        };
        if event.pressed_button != Some(MouseButton::Left) {
            self.press = None;
            cx.notify();
            return;
        }
        let moved = event.position - at;
        if f32::from(moved.x).hypot(f32::from(moved.y)) <= DRAG_START {
            return;
        }
        // AppKit carries the icon from here and keeps the button's release; the row is let go now.
        self.press = None;
        super::drag::begin_drag(window, &self.bundle);
        cx.notify();
    }

    fn header(&self, ui: Ui) -> impl IntoElement {
        let tk = ui.tk;
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(icon("ui/shield", px(16.), tk.ink_icon))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(text::BODY.size)
                    .line_height(text::BODY.line_height)
                    .font_weight(ui.medium)
                    .text_color(tk.ink)
                    .child(super::title(self.ask.pane)),
            )
            .child(
                IconButton::new(ui, "permission-guide-close", "close")
                    .on_click(|_, window, _| window.remove_window()),
            )
    }

    /// Sid's row, which the person drags into the list.
    fn carry(&self, ui: Ui, cx: &mut Context<Self>) -> impl IntoElement {
        let tk = ui.tk;
        let pressed = self.press.is_some();
        div()
            .id("permission-guide-sid")
            .flex_none()
            .h(px(ROW_HEIGHT))
            .flex()
            .items_center()
            .gap(px(12.))
            .px(px(12.))
            .rounded(radius::FIELD)
            .bg(if pressed { tk.fill_hover } else { tk.panel })
            .border_1()
            .border_color(tk.hairline_control)
            .hover(move |row| row.bg(tk.fill_chip))
            .cursor(if pressed {
                CursorStyle::ClosedHand
            } else {
                CursorStyle::OpenHand
            })
            .child(img(app_icon()).flex_none().size(px(40.)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(line("Sid".into(), text::LABEL, tk.ink).font_weight(ui.medium))
                    .child(line(
                        t("Drag into the list above").into(),
                        text::CAPTION,
                        tk.ink_secondary,
                    )),
            )
            .child(nudge(tk))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|view, event: &MouseDownEvent, _, cx| {
                    view.press = Some(event.position);
                    cx.notify();
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|view, _, _, cx| {
                    view.press = None;
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(Self::moved))
    }

    /// The row once System Settings took Sid.
    fn taken(&self, ui: Ui) -> impl IntoElement {
        let tk = ui.tk;
        div()
            .flex_none()
            .h(px(ROW_HEIGHT))
            .flex()
            .items_center()
            .gap(px(12.))
            .px(px(12.))
            .rounded(radius::FIELD)
            .bg(tk.success_wash)
            .child(icon("ui/check", px(18.), tk.success))
            .child(div().flex_1().min_w_0().child(
                line(t("Dropped into the list").into(), text::LABEL, tk.ink).font_weight(ui.medium),
            ))
            .child(
                Button::new(ui, "permission-guide-done", t("Got it"))
                    .primary()
                    .on_click(|_, window, _| window.remove_window()),
            )
    }
}

/// A line of text in `step`'s size.
fn line(words: SharedString, step: text::Step, color: gpui::Rgba) -> gpui::Div {
    div()
        .text_size(step.size)
        .line_height(step.line_height)
        .text_color(color)
        .child(words)
}

/// A chevron up, towards the list, that bobs gently unless less motion is asked for.
fn nudge(tk: Tokens) -> AnyElement {
    let arrow = icon("ui/chevron-up", px(18.), tk.ink_icon);
    if reduced_motion() {
        return arrow.into_any_element();
    }
    arrow
        .with_animation(
            "permission-guide-nudge",
            gpui::Animation::new(Duration::from_millis(1400))
                .repeat()
                .with_easing(gpui::bounce(gpui::ease_in_out)),
            |arrow, rise| {
                arrow.with_transformation(Transformation::translate(point(px(0.), px(-3. * rise))))
            },
        )
        .into_any_element()
}

fn app_icon() -> Arc<Image> {
    static IMAGE: OnceLock<Arc<Image>> = OnceLock::new();
    IMAGE
        .get_or_init(|| Arc::new(Image::from_bytes(ImageFormat::Png, ICON.to_vec())))
        .clone()
}

/// Figtree where it is installed, the system's face where it is not.
fn family(cx: &App) -> &'static str {
    static FAMILY: OnceLock<&'static str> = OnceLock::new();
    FAMILY.get_or_init(|| text::family(&cx.text_system().all_font_names()))
}

impl Render for GuideView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = matches!(
            window.appearance(),
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        );
        let family = family(cx);
        let ui = Ui::new(Tokens::of(dark), family);
        let tk = ui.tk;
        let (row, words) = if self.dropped {
            (
                self.taken(ui).into_any_element(),
                format!(
                    "{} {}",
                    t("Check that Sid’s switch is on. When macOS asks, choose Quit & Reopen."),
                    self.ask.then
                ),
            )
        } else {
            (
                self.carry(ui, cx).into_any_element(),
                format!(
                    "{} {} {}",
                    self.ask.why,
                    t("macOS may ask for your password."),
                    t("Already in the list? Turn Sid on there.")
                ),
            )
        };
        div()
            .size_full()
            .flex()
            .pt(px(place::MARGIN_TOP as f32))
            .px(px(place::MARGIN_X as f32))
            .pb(px(place::MARGIN_BOTTOM as f32))
            .font_family(family)
            .child(
                div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .gap(px(GAP))
                    .p(px(PAD))
                    .rounded(radius::CARD)
                    .bg(tk.card)
                    .border_1()
                    .border_color(tk.hairline_card)
                    .shadow(shadow(tk.shadow_pop))
                    .child(self.header(ui))
                    .child(row)
                    .child(line(words.into(), text::DETAIL, tk.ink_secondary)),
            )
    }
}
