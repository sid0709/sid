//! Buttons, as the canvas draws them (`.b` and `.gw`): a rounded rectangle with a hairline ring
//! that takes no room and a wash that fades in under the pointer, or ink for the one thing a sheet
//! is for; a button with an icon; and the link at the end of a row, what it leads to and a
//! chevron. Every one has the corners of a dropdown (`radius::BUTTON`), never a pill's.

use design_tokens::{SID_BLUE, brand, control, radius, shadow, text};
use gpui::{App, ClickEvent, Div, ElementId, Rgba, SharedString, Window, div, prelude::*};

use crate::{
    Press, Ui, icon,
    motion::{faded, lit, mix, on_hover},
};

/// A hairline round a part, inside its edge, that takes no room: the canvas's
/// `box-shadow: inset 0 0 0 1px`. It has a button's corners; a part with others rounds it itself.
pub(crate) fn ring(color: Rgba) -> Div {
    div()
        .absolute()
        .inset_0()
        .rounded(radius::BUTTON)
        .border_1()
        .border_color(color)
}

/// A button: a hairline round it and a wash under the pointer; or, [`Button::primary`], ink with
/// the card's colour on it, grey while it cannot be pressed; or, [`Button::brand`], Sid's blue,
/// for what Sid asks the person to do.
#[derive(IntoElement)]
pub struct Button {
    ui: Ui,
    id: ElementId,
    label: SharedString,
    primary: bool,
    brand: bool,
    color: Option<Rgba>,
    disabled: bool,
    press: Option<Press>,
}

impl Button {
    pub fn new(ui: Ui, id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            ui,
            id: id.into(),
            label: label.into(),
            primary: false,
            brand: false,
            color: None,
            disabled: false,
            press: None,
        }
    }

    pub fn primary(mut self) -> Self {
        self.primary = true;
        self
    }

    pub fn brand(mut self) -> Self {
        self.brand = true;
        self
    }

    /// The label's colour, for a button that removes or resets.
    pub fn color(mut self, color: Rgba) -> Self {
        self.color = Some(color);
        self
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

impl RenderOnce for Button {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Ui { tk, medium } = self.ui;
        let (state, hover, _) = lit(&self.id, false, window, cx);
        let hover = if self.disabled { 0. } else { hover };
        let button = div()
            .id(self.id)
            .flex_none()
            .relative()
            .h(control::BUTTON_HEIGHT)
            .px(control::BUTTON_PAD_X)
            .flex()
            .items_center()
            .justify_center()
            .rounded(radius::BUTTON)
            .text_size(text::BODY.size)
            .line_height(text::BODY.line_height)
            .font_weight(medium)
            .whitespace_nowrap();
        let button = if self.brand {
            button
                .bg(mix(SID_BLUE, brand::HOVER, hover))
                .text_color(brand::ON)
                .shadow(shadow(brand::GLOW))
                .child(self.label)
        } else if self.primary {
            button
                .bg(if self.disabled {
                    tk.primary_disabled
                } else {
                    mix(tk.primary, tk.primary_hover, hover)
                })
                .text_color(tk.on_primary)
                .child(self.label)
        } else {
            button
                .bg(faded(tk.hover_ghost, hover))
                .text_color(self.color.unwrap_or(tk.ink))
                .when(self.disabled, |button| {
                    button.opacity(control::DISABLED_OPACITY)
                })
                .child(self.label)
                .child(ring(tk.hairline_strong))
        };
        button.when(!self.disabled, |button| {
            button
                .cursor_pointer()
                .on_hover(on_hover(state))
                .when_some(self.press, |button, press| button.on_click(press))
        })
    }
}

/// A button with only an icon, such as the pencil that edits a row and the bin that removes it.
#[derive(IntoElement)]
pub struct IconButton {
    ui: Ui,
    id: ElementId,
    path: SharedString,
    disabled: bool,
    press: Option<Press>,
}

impl IconButton {
    /// `path` is the icon's in the app's assets.
    pub fn new(ui: Ui, id: impl Into<ElementId>, path: impl Into<SharedString>) -> Self {
        Self {
            ui,
            id: id.into(),
            path: path.into(),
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

impl RenderOnce for IconButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tk = self.ui.tk;
        let (state, hover, _) = lit(&self.id, false, window, cx);
        let hover = if self.disabled { 0. } else { hover };
        div()
            .id(self.id)
            .flex_none()
            .size(control::ICON_BUTTON)
            .flex()
            .items_center()
            .justify_center()
            .rounded(radius::BUTTON)
            .bg(faded(tk.fill_hover, hover))
            .when(self.disabled, |button| {
                button.opacity(control::DISABLED_OPACITY)
            })
            .when(!self.disabled, |button| {
                button
                    .cursor_pointer()
                    .on_hover(on_hover(state))
                    .when_some(self.press, |button, press| button.on_click(press))
            })
            .child(icon(self.path, control::ICON, tk.ink_icon))
    }
}

/// What a row leads to, at its end: a button with what is there now, when something is said of
/// it, and a chevron; a wash fades in under the pointer.
#[derive(IntoElement)]
pub struct LinkPill {
    ui: Ui,
    id: ElementId,
    value: Option<SharedString>,
    press: Option<Press>,
}

impl LinkPill {
    pub fn new(ui: Ui, id: impl Into<ElementId>) -> Self {
        Self {
            ui,
            id: id.into(),
            value: None,
            press: None,
        }
    }

    pub fn value(mut self, value: Option<SharedString>) -> Self {
        self.value = value;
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

impl RenderOnce for LinkPill {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tk = self.ui.tk;
        let (state, hover, _) = lit(&self.id, false, window, cx);
        let said = self.value.is_some();
        div()
            .id(self.id)
            .flex_none()
            .h(control::LINK_HEIGHT)
            .min_w(control::LINK_HEIGHT)
            .when(said, |pill| {
                pill.pl(control::LINK_PAD_LEFT).pr(control::LINK_PAD_RIGHT)
            })
            .when(!said, |pill| pill.px(control::LINK_PAD_RIGHT))
            .flex()
            .items_center()
            .justify_center()
            .gap(control::LINK_GAP)
            .rounded(radius::button(f32::from(control::LINK_HEIGHT)))
            .bg(faded(tk.hover_ghost, hover))
            .text_size(text::DETAIL.size)
            .line_height(text::DETAIL.line_height)
            .text_color(tk.ink_secondary)
            .whitespace_nowrap()
            .cursor_pointer()
            .on_hover(on_hover(state))
            .when_some(self.press, |pill, press| pill.on_click(press))
            .when_some(self.value, |pill, value| pill.child(value))
            .child(icon(
                "ui/chevron-right",
                control::LINK_CHEVRON,
                tk.ink_secondary,
            ))
    }
}
