//! Colours to choose: a swatch, and the pad where a tint's colours are placed by hue (across) and
//! saturation (up), each a knob to drag. A colour is a hue and a saturation from 0 to 1000.

use std::rc::Rc;

use design_tokens::{radius, tint};
use gpui::{
    App, Bounds, BoxShadow, ElementId, Hsla, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, Point, SharedString, Window, canvas, div, hsla, linear_color_stop,
    linear_gradient, point, prelude::*, px, rgba,
};

use crate::{IconButton, Ui};

/// A colour: its hue and its saturation, from 0 to 1000.
pub type Hue = (u16, u16);

/// What a change of the pad's colours does.
pub type OnColors = Rc<dyn Fn(&[Hue], &mut Window, &mut App)>;

/// The colour of `hue` at `lightness` (0 to 100), its saturation scaled by `scale`.
pub fn hue_color((hue, saturation): Hue, scale: f32, lightness: f32) -> Hsla {
    hsla(
        f32::from(hue) * 0.36 / 360.,
        (f32::from(saturation) * 0.1 * scale / 100.).clamp(0., 1.),
        lightness / 100.,
        1.,
    )
}

/// A swatch: a round of one colour, or of two or three blended, chosen with an ink ring.
#[derive(IntoElement)]
pub struct Swatch {
    ui: Ui,
    id: ElementId,
    colors: Vec<Hsla>,
    chosen: bool,
    press: Option<crate::Press>,
}

impl Swatch {
    pub fn new(ui: Ui, id: impl Into<ElementId>, colors: Vec<Hsla>) -> Self {
        Self {
            ui,
            id: id.into(),
            colors,
            chosen: false,
            press: None,
        }
    }

    pub fn chosen(mut self, chosen: bool) -> Self {
        self.chosen = chosen;
        self
    }

    pub fn on_click(
        mut self,
        press: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.press = Some(Box::new(press));
        self
    }
}

impl RenderOnce for Swatch {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let tk = self.ui.tk;
        let half = tint::SWATCH_FILL / 2.;
        // GPUI blends two colours in a gradient: three are drawn as two halves.
        let fill = match self.colors.as_slice() {
            [] => div().size(tint::SWATCH_FILL),
            [one] => div().size(tint::SWATCH_FILL).bg(*one),
            [from, to] => div().size(tint::SWATCH_FILL).bg(linear_gradient(
                135.,
                linear_color_stop(*from, 0.),
                linear_color_stop(*to, 1.),
            )),
            [from, middle, to, ..] => div()
                .size(tint::SWATCH_FILL)
                .flex()
                .child(div().w(half).h_full().bg(linear_gradient(
                    135.,
                    linear_color_stop(*from, 0.),
                    linear_color_stop(*middle, 1.),
                )))
                .child(div().w(half).h_full().bg(linear_gradient(
                    135.,
                    linear_color_stop(*middle, 0.),
                    linear_color_stop(*to, 1.),
                ))),
        }
        .rounded(radius::PILL)
        .overflow_hidden()
        .border_1()
        .border_color(tk.hairline_card);
        div()
            .id(self.id)
            .size(tint::SWATCH)
            .flex()
            .items_center()
            .justify_center()
            .rounded(radius::PILL)
            .when(self.chosen, |swatch| swatch.border_2().border_color(tk.ink))
            .cursor_pointer()
            .when_some(self.press, |swatch, press| swatch.on_click(press))
            .child(fill)
    }
}

/// The pad's own state, kept while it is drawn: the colours as they are being placed, which one
/// the knob moves, whether a drag goes on and moved a knob, and where the pad was drawn.
struct Placing {
    colors: Vec<Hue>,
    seen: Vec<Hue>,
    chosen: usize,
    dragging: bool,
    moved: bool,
    bounds: Option<Bounds<Pixels>>,
}

impl Placing {
    /// The colour under `position` on the pad.
    fn hue_at(&self, position: Point<Pixels>) -> Option<Hue> {
        let bounds = self.bounds?;
        let along = |offset: Pixels, length: Pixels| {
            (1000. * f32::from(offset) / f32::from(length).max(1.))
                .round()
                .clamp(0., 1000.) as u16
        };
        Some((
            along(position.x - bounds.origin.x, bounds.size.width),
            1000 - along(position.y - bounds.origin.y, bounds.size.height),
        ))
    }

    /// The knob whose round `position` is in, if one is.
    fn knob_at(&self, position: Point<Pixels>) -> Option<usize> {
        let bounds = self.bounds?;
        self.colors.iter().position(|&color| {
            let center = knob_center(color, bounds);
            let (dx, dy) = (position.x - center.x, position.y - center.y);
            f32::from(dx).hypot(f32::from(dy)) <= f32::from(tint::KNOB) / 2.
        })
    }
}

/// Where the knob of `color` stands on a pad drawn at `bounds`, kept in from its edges.
fn knob_center((hue, saturation): Hue, bounds: Bounds<Pixels>) -> Point<Pixels> {
    let inset = tint::KNOB_INSET;
    let x = (bounds.size.width * (f32::from(hue) / 1000.))
        .clamp(inset, (bounds.size.width - inset).max(inset));
    let y = (bounds.size.height * (1. - f32::from(saturation) / 1000.))
        .clamp(inset, (bounds.size.height - inset).max(inset));
    point(bounds.origin.x + x, bounds.origin.y + y)
}

/// The pad of a tint's colours: hue across, saturation up, a knob for each colour (one to three).
/// A press places the chosen knob, or chooses the knob pressed; a drag moves it; letting go hands
/// the colours to [`TintPad::on_change`], as do the buttons for one colour fewer or more.
#[derive(IntoElement)]
pub struct TintPad {
    ui: Ui,
    id: SharedString,
    colors: Vec<Hue>,
    on_change: Option<OnColors>,
}

impl TintPad {
    pub fn new(ui: Ui, id: impl Into<SharedString>, colors: Vec<Hue>) -> Self {
        Self {
            ui,
            id: id.into(),
            colors,
            on_change: None,
        }
    }

    pub fn on_change(
        mut self,
        on_change: impl Fn(&[Hue], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(on_change));
        self
    }
}

/// The most colours a tint blends.
const MOST: usize = 3;

impl RenderOnce for TintPad {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let ui = self.ui;
        let given = self.colors.clone();
        let id = self.id;
        let state = window.use_keyed_state(ElementId::Name(id.clone()), cx, |_, _| Placing {
            colors: given.clone(),
            seen: given.clone(),
            chosen: 0,
            dragging: false,
            moved: false,
            bounds: None,
        });
        // Colours changed elsewhere (a preset, a reset) are taken, unless a drag goes on.
        let (colors, chosen, bounds) = state.update(cx, |placing, _| {
            if placing.seen != given && !placing.dragging {
                placing.colors = given.clone();
                placing.seen = given.clone();
            }
            placing.chosen = placing.chosen.min(placing.colors.len().saturating_sub(1));
            (placing.colors.clone(), placing.chosen, placing.bounds)
        });
        let on_change = self.on_change.clone();
        let hand_on = move |state: &gpui::Entity<Placing>, window: &mut Window, cx: &mut App| {
            let colors = state.read(cx).colors.clone();
            if let Some(on_change) = &on_change {
                on_change(&colors, window, cx);
            }
        };
        // The hues side by side, twelve bands of two colours each, under a wash that whitens
        // them toward the bottom, where saturation is least.
        let bands = (0..12).map(|band| {
            div().flex_1().h_full().bg(linear_gradient(
                90.,
                linear_color_stop(hsla(band as f32 * 30. / 360., 0.85, 0.62, 1.), 0.),
                linear_color_stop(hsla((band + 1) as f32 * 30. / 360., 0.85, 0.62, 1.), 1.),
            ))
        });
        let knobs = bounds.map(|bounds| {
            colors.iter().enumerate().map(move |(index, &color)| {
                let size = if index == chosen {
                    tint::KNOB_CHOSEN
                } else {
                    tint::KNOB
                };
                let center = knob_center(color, bounds);
                let shadow = if index == chosen {
                    (10., 0.4)
                } else {
                    (6., 0.2)
                };
                // A white round with the colour inside it, as a knob with a white border.
                div()
                    .absolute()
                    .left(center.x - bounds.origin.x - size / 2.)
                    .top(center.y - bounds.origin.y - size / 2.)
                    .size(size)
                    .p(tint::KNOB_BORDER)
                    .rounded(radius::PILL)
                    .bg(rgba(0xffffffff))
                    .shadow(vec![BoxShadow {
                        color: hsla(0., 0., 0., shadow.1),
                        offset: point(px(0.), px(1.)),
                        blur_radius: px(shadow.0),
                        spread_radius: px(0.),
                    }])
                    .child(
                        div()
                            .size_full()
                            .rounded(radius::PILL)
                            .bg(hue_color(color, 1., 63.)),
                    )
            })
        });
        let pad = div()
            .id(ElementId::Name(id.clone()))
            .relative()
            .w_full()
            .h(tint::PAD_HEIGHT)
            .rounded(tint::PAD_RADIUS)
            .overflow_hidden()
            .cursor_crosshair()
            .child(div().absolute().inset_0().flex().children(bands))
            .child(div().absolute().inset_0().bg(linear_gradient(
                180.,
                linear_color_stop(hsla(0., 0., 1., 0.), 0.),
                linear_color_stop(hsla(0., 0., 1., 0.92), 1.),
            )))
            .child({
                let state = state.clone();
                canvas(
                    move |bounds, _, cx| {
                        state.update(cx, |placing, _| placing.bounds = Some(bounds))
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full()
            })
            .children(knobs.into_iter().flatten())
            .on_mouse_down(MouseButton::Left, {
                let state = state.clone();
                move |event: &MouseDownEvent, _, cx| {
                    state.update(cx, |placing, cx| {
                        if let Some(knob) = placing.knob_at(event.position) {
                            placing.chosen = knob;
                        } else if let Some(color) = placing.hue_at(event.position) {
                            let chosen = placing.chosen;
                            if let Some(place) = placing.colors.get_mut(chosen) {
                                *place = color;
                                placing.moved = true;
                            }
                        }
                        placing.dragging = true;
                        cx.notify();
                    });
                }
            })
            .on_mouse_move({
                let state = state.clone();
                move |event: &MouseMoveEvent, _, cx| {
                    if event.pressed_button != Some(MouseButton::Left) {
                        return;
                    }
                    state.update(cx, |placing, cx| {
                        if !placing.dragging {
                            return;
                        }
                        if let Some(color) = placing.hue_at(event.position) {
                            let chosen = placing.chosen;
                            if let Some(place) = placing.colors.get_mut(chosen) {
                                *place = color;
                                placing.moved = true;
                                cx.notify();
                            }
                        }
                    });
                }
            });
        // Letting go, on the pad or off it, ends the drag; a knob moved hands the colours on.
        let let_go = {
            let state = state.clone();
            let hand_on = hand_on.clone();
            move |_: &MouseUpEvent, window: &mut Window, cx: &mut App| {
                let moved = state.update(cx, |placing, cx| {
                    let moved = placing.dragging && placing.moved;
                    placing.dragging = false;
                    placing.moved = false;
                    cx.notify();
                    moved
                });
                if moved {
                    hand_on(&state, window, cx);
                }
            }
        };
        let pad = pad
            .on_mouse_up(MouseButton::Left, let_go.clone())
            .on_mouse_up_out(MouseButton::Left, let_go);
        let count = colors.len();
        let fewer = IconButton::new(
            ui,
            ElementId::Name(format!("{id}-fewer").into()),
            "ui/minus",
        )
        .disabled(count <= 1)
        .on_click({
            let (state, hand_on) = (state.clone(), hand_on.clone());
            move |_, window, cx| {
                state.update(cx, |placing, cx| {
                    if placing.colors.len() > 1 {
                        placing.colors.remove(placing.chosen);
                        placing.chosen = placing.chosen.min(placing.colors.len() - 1);
                    }
                    cx.notify();
                });
                hand_on(&state, window, cx);
            }
        });
        let more = IconButton::new(ui, ElementId::Name(format!("{id}-more").into()), "ui/plus")
            .disabled(count >= MOST)
            .on_click(move |_, window, cx| {
                state.update(cx, |placing, cx| {
                    if placing.colors.len() < MOST {
                        let (hue, saturation) = placing.colors[placing.chosen];
                        placing.colors.push(((hue + 260) % 1000, saturation));
                        placing.chosen = placing.colors.len() - 1;
                    }
                    cx.notify();
                });
                hand_on(&state, window, cx);
            });
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(tint::BODY_GAP)
            .child(pad)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(tint::ACTIONS_GAP)
                    .child(fewer)
                    .child(more),
            )
    }
}

/// A dot of a colour, before a row's words: a highlight's colour.
#[derive(IntoElement)]
pub struct Dot {
    color: gpui::Rgba,
}

impl Dot {
    pub fn new(color: gpui::Rgba) -> Self {
        Self { color }
    }
}

impl RenderOnce for Dot {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .size(design_tokens::highlight::DOT)
            .rounded(radius::PILL)
            .bg(self.color)
    }
}
