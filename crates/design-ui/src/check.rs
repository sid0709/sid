//! A box to tick, and a chart of counts by day.

use design_tokens::{chart, control, radius};
use gpui::{App, ClickEvent, ElementId, SharedString, Window, div, prelude::*, relative};

use crate::{
    Press, Ui,
    button::ring,
    icon,
    motion::{faded, lit, mix, on_hover, over},
};

/// A box to tick: a hairline square that turns ink with a white tick, fading as it turns.
#[derive(IntoElement)]
pub struct Checkbox {
    ui: Ui,
    id: ElementId,
    checked: bool,
    disabled: bool,
    press: Option<Press>,
}

impl Checkbox {
    pub fn new(ui: Ui, id: impl Into<ElementId>, checked: bool) -> Self {
        Self {
            ui,
            id: id.into(),
            checked,
            disabled: false,
            press: None,
        }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_click(
        mut self,
        press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.press = Some(Box::new(press));
        self
    }
}

impl RenderOnce for Checkbox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tk = self.ui.tk;
        let (state, hover, tick) = lit(&self.id, self.checked, window, cx);
        let hover = if self.disabled || self.checked {
            0.
        } else {
            hover
        };
        let ground = mix(tk.card, over(tk.card, tk.hover_ghost), hover);
        div()
            .id(self.id)
            .flex_none()
            .relative()
            .size(control::CHECKBOX)
            .flex()
            .items_center()
            .justify_center()
            .rounded(control::CHECKBOX_RADIUS)
            .bg(mix(ground, tk.primary, tick))
            .child(
                div()
                    .opacity(tick)
                    .child(icon("ui/check", control::CHECK, tk.on_primary)),
            )
            .child(ring(faded(tk.hairline_strong, 1. - tick)).rounded(control::CHECKBOX_RADIUS))
            .when(self.disabled, |check| {
                check.opacity(control::DISABLED_OPACITY)
            })
            .when(!self.disabled, |check| {
                check
                    .cursor_pointer()
                    .on_hover(on_hover(state))
                    .when_some(self.press, |check, press| check.on_click(press))
            })
    }
}

/// Counts by day as bars side by side, each as tall as its share of the largest; a day with
/// nothing counted is a faint sliver.
#[derive(IntoElement)]
pub struct Bars {
    ui: Ui,
    days: Vec<(SharedString, u64)>,
}

impl Bars {
    /// `days` is each day's name and count, oldest first.
    pub fn new(ui: Ui, days: Vec<(SharedString, u64)>) -> Self {
        Self { ui, days }
    }
}

impl RenderOnce for Bars {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let tk = self.ui.tk;
        let tallest = self
            .days
            .iter()
            .map(|(_, count)| *count)
            .max()
            .unwrap_or(0)
            .max(1);
        div()
            .w_full()
            .h(chart::HEIGHT)
            .flex()
            .items_end()
            .gap(chart::GAP)
            .children(self.days.into_iter().map(move |(_, count)| {
                let share = (count * 100 / tallest).max(if count > 0 { 4 } else { 1 });
                div()
                    .flex_1()
                    .h(relative(share as f32 / 100.))
                    .min_h(chart::BAR_MIN)
                    .rounded(chart::BAR_RADIUS)
                    .bg(tk.ink)
                    .when(count == 0, |bar| bar.opacity(chart::EMPTY_OPACITY))
            }))
            .rounded(radius::SMALL)
    }
}

/// A bar that fills to `fraction` of its track, in `color`, as something goes on.
#[derive(IntoElement)]
pub struct Progress {
    ui: Ui,
    fraction: f32,
    color: gpui::Rgba,
}

impl Progress {
    pub fn new(ui: Ui, fraction: f32, color: gpui::Rgba) -> Self {
        Self {
            ui,
            fraction: fraction.clamp(0., 1.),
            color,
        }
    }
}

impl RenderOnce for Progress {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .mt(design_tokens::progress::TOP)
            .w_full()
            .h(design_tokens::progress::HEIGHT)
            .rounded(design_tokens::progress::RADIUS)
            .bg(self.ui.tk.fill_track)
            .child(
                div()
                    .h_full()
                    .w(relative(self.fraction))
                    .rounded(design_tokens::progress::RADIUS)
                    .bg(self.color),
            )
    }
}
