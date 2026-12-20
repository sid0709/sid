//! A choice: chips for a few side by side, and a menu for more, a field that shows the one chosen
//! and, open, the list of all of them under it.

use design_tokens::{control, menu, radius, shadow, text};
use gpui::{
    AnchoredPositionMode, App, Corner, ElementId, MouseButton, MouseDownEvent, SharedString,
    Window, anchored, deferred, div, point, prelude::*, px,
};

use crate::{
    Press, Ui,
    button::ring,
    icon,
    motion::{faded, lit, mix, on_hover, over},
};

/// What a press on the veil under an open menu does.
pub type PressDown = Box<dyn Fn(&MouseDownEvent, &mut Window, &mut App) + 'static>;

/// One of the choices: its name, whether it is the one chosen, and what choosing it does.
pub struct Choice {
    pub label: SharedString,
    pub chosen: bool,
    pub press: Press,
}

/// A choice of a few: chips side by side, wrapping when they do not fit, the chosen one ink.
#[derive(IntoElement)]
pub struct Chips {
    ui: Ui,
    id: SharedString,
    choices: Vec<Choice>,
    disabled: bool,
}

impl Chips {
    pub fn new(ui: Ui, id: impl Into<SharedString>, choices: Vec<Choice>) -> Self {
        Self {
            ui,
            id: id.into(),
            choices,
            disabled: false,
        }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for Chips {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let (ui, id, disabled) = (self.ui, self.id, self.disabled);
        div()
            .flex()
            .flex_wrap()
            .justify_end()
            .gap(control::CHIP_GAP)
            .max_w(control::CHIPS_MAX_WIDTH)
            .when(disabled, |chips| chips.opacity(control::DISABLED_OPACITY))
            .children(
                self.choices
                    .into_iter()
                    .enumerate()
                    .map(|(index, choice)| Chip {
                        ui,
                        id: ElementId::NamedInteger(id.clone(), index as u64),
                        choice,
                        disabled,
                    }),
            )
    }
}

/// One chip. Under the pointer an unchosen chip takes the ghost wash; chosen, it fades to ink as
/// its ring fades out.
#[derive(IntoElement)]
struct Chip {
    ui: Ui,
    id: ElementId,
    choice: Choice,
    disabled: bool,
}

impl RenderOnce for Chip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Ui { tk, medium } = self.ui;
        let chosen = self.choice.chosen;
        let (state, hover, choice) = lit(&self.id, chosen, window, cx);
        let hover = if self.disabled || chosen { 0. } else { hover };
        let ground = mix(tk.card, over(tk.card, tk.hover_ghost), hover);
        div()
            .id(self.id)
            .relative()
            .h(control::CHIP_HEIGHT)
            .px(control::CHIP_PAD_X)
            .flex()
            .items_center()
            .rounded(radius::BUTTON)
            .bg(mix(ground, tk.primary, choice))
            .text_color(if chosen { tk.on_primary } else { tk.ink })
            .text_size(text::DETAIL.size)
            .line_height(text::DETAIL.line_height)
            .font_weight(medium)
            .whitespace_nowrap()
            .child(self.choice.label)
            .child(ring(faded(tk.hairline_strong, 1. - choice)))
            .when(!self.disabled, |chip| {
                chip.cursor_pointer()
                    .on_hover(on_hover(state))
                    .on_click(self.choice.press)
            })
    }
}

/// A menu of choices: a field that shows the one chosen. Open, the list of all of them hangs
/// under it, its right edge at the field's, over everything else, above a veil that closes it on a
/// press anywhere but the list.
#[derive(IntoElement)]
pub struct Menu {
    ui: Ui,
    id: SharedString,
    choices: Vec<Choice>,
    close: Option<PressDown>,
    toggle: Option<Press>,
}

impl Menu {
    pub fn new(ui: Ui, id: impl Into<SharedString>, choices: Vec<Choice>) -> Self {
        Self {
            ui,
            id: id.into(),
            choices,
            close: None,
            toggle: None,
        }
    }

    /// Open, with what a press on the veil does (it closes the menu).
    pub fn open(mut self, close: Option<PressDown>) -> Self {
        self.close = close;
        self
    }

    /// What a press on the field does (it opens or closes the menu).
    pub fn on_toggle(mut self, toggle: Press) -> Self {
        self.toggle = Some(toggle);
        self
    }
}

impl RenderOnce for Menu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Ui { tk, medium } = self.ui;
        let id = self.id;
        let field_id = ElementId::Name(id.clone());
        let (state, hover, _) = lit(&field_id, false, window, cx);
        let open = self.close.is_some();
        let shown = self
            .choices
            .iter()
            .find(|choice| choice.chosen)
            .map(|choice| choice.label.clone())
            .unwrap_or_default();
        let field = div()
            .id(field_id)
            .relative()
            .h(control::FIELD_HEIGHT)
            .min_w(menu::FIELD_MIN_WIDTH)
            .max_w(menu::FIELD_MAX_WIDTH)
            .px(control::FIELD_PAD_X)
            .flex()
            .items_center()
            .justify_between()
            .gap(menu::FIELD_GAP)
            .rounded(radius::FIELD)
            .bg(over(tk.card, faded(tk.hover_ghost, hover)))
            .text_size(text::DETAIL.size)
            .line_height(text::DETAIL.line_height)
            .font_weight(medium)
            .cursor_pointer()
            .on_hover(on_hover(state))
            .when_some(self.toggle, |field, toggle| field.on_click(toggle))
            .child(div().min_w_0().truncate().child(shown))
            .child(icon("ui/chevron-down", menu::CHEVRON, tk.ink_icon))
            .child(ring(if open { tk.ink } else { tk.hairline_control }).rounded(radius::FIELD));
        let menu_ = div().relative().child(field);
        let Some(close) = self.close else {
            return menu_;
        };
        let list = div()
            .id(SharedString::from(format!("{id}-list")))
            .occlude()
            .min_w(menu::LIST_MIN_WIDTH)
            .max_h(menu::LIST_MAX_HEIGHT)
            .overflow_y_scroll()
            .p(menu::LIST_PAD)
            .flex()
            .flex_col()
            .rounded(radius::FIELD)
            .bg(tk.card)
            .shadow(
                shadow(tk.card_edge)
                    .into_iter()
                    .take(1)
                    .chain(shadow(tk.shadow_pop))
                    .collect(),
            )
            .text_size(text::DETAIL.size)
            .line_height(text::DETAIL.line_height)
            .children(
                self.choices
                    .into_iter()
                    .enumerate()
                    .map(|(index, choice)| Item {
                        ui: self.ui,
                        id: ElementId::NamedInteger(
                            SharedString::from(format!("{id}-choice")),
                            index as u64,
                        ),
                        choice,
                    }),
            );
        // Under the list, the veil takes every press, so nothing beneath it is pressed with it.
        let window_size = window.viewport_size();
        let veil = div()
            .id(SharedString::from(format!("{id}-veil")))
            .occlude()
            .w(window_size.width)
            .h(window_size.height)
            .on_mouse_down(MouseButton::Left, close);
        menu_
            .child(
                deferred(
                    anchored()
                        .position(point(px(0.), px(0.)))
                        .position_mode(AnchoredPositionMode::Window)
                        .child(veil),
                )
                .with_priority(1),
            )
            // The list hangs from the field's bottom right corner: an anchored element stands
            // where its parent puts it, here a point at that corner, a drop below.
            .child(
                div()
                    .absolute()
                    .right_0()
                    .top(control::FIELD_HEIGHT + menu::DROP)
                    .child(
                        deferred(
                            anchored()
                                .anchor(Corner::TopRight)
                                .snap_to_window_with_margin(menu::WINDOW_MARGIN)
                                .child(list),
                        )
                        .with_priority(2),
                    ),
            )
    }
}

/// A choice in an open menu: a check by the chosen one, a wash under the pointer.
#[derive(IntoElement)]
struct Item {
    ui: Ui,
    id: ElementId,
    choice: Choice,
}

impl RenderOnce for Item {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tk = self.ui.tk;
        let chosen = self.choice.chosen;
        let (state, hover, _) = lit(&self.id, false, window, cx);
        div()
            .id(self.id)
            .flex_none()
            .h(menu::ITEM_HEIGHT)
            .px(menu::ITEM_PAD_X)
            .flex()
            .items_center()
            .gap(menu::ITEM_GAP)
            .rounded(radius::SMALL)
            .bg(faded(tk.fill_hover, hover))
            .cursor_pointer()
            .on_hover(on_hover(state))
            .on_click(self.choice.press)
            .child(div().w(menu::CHECK).flex_none().when(chosen, |mark| {
                mark.child(icon("ui/check", menu::CHECK, tk.ink))
            }))
            .child(
                div()
                    .truncate()
                    .when(chosen, |label| label.font_weight(text::SEMIBOLD))
                    .child(self.choice.label),
            )
    }
}
