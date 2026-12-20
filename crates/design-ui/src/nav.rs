//! The list of sections beside a page: an item, its icon and its name, and the name of a group of
//! items. The chosen item is a white card in a hairline ring with a soft shadow; the others take
//! the ghost wash under the pointer; between the two each fades for the canvas's quick time.

use design_tokens::{nav, radius, text};
use gpui::{App, ClickEvent, ElementId, SharedString, Window, div, prelude::*};

use crate::{
    Press, Ui, icon,
    motion::{faded, lit, mix, on_hover, shadow_at},
};

#[derive(IntoElement)]
pub struct NavItem {
    ui: Ui,
    id: ElementId,
    path: SharedString,
    label: SharedString,
    chosen: bool,
    press: Option<Press>,
}

impl NavItem {
    /// `path` is the icon's in the app's assets.
    pub fn new(
        ui: Ui,
        id: impl Into<ElementId>,
        path: impl Into<SharedString>,
        label: impl Into<SharedString>,
    ) -> Self {
        Self {
            ui,
            id: id.into(),
            path: path.into(),
            label: label.into(),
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
        press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.press = Some(Box::new(press));
        self
    }
}

impl RenderOnce for NavItem {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Ui { tk, medium } = self.ui;
        let chosen = self.chosen;
        let (state, hover, choice) = lit(&self.id, chosen, window, cx);
        let hover = if chosen { 0. } else { hover };
        div()
            .id(self.id)
            .flex_none()
            .h(nav::ITEM_HEIGHT)
            .px(nav::ITEM_PAD_X)
            .flex()
            .items_center()
            .gap(nav::ITEM_GAP)
            .rounded(radius::ROW)
            .bg(mix(faded(tk.hover_ghost, hover), tk.card, choice))
            .shadow(shadow_at(tk.chosen_edge, choice))
            .font_weight(if chosen { text::SEMIBOLD } else { medium })
            .cursor_pointer()
            .on_hover(on_hover(state))
            .when_some(self.press, |item, press| item.on_click(press))
            .child(icon(
                self.path,
                nav::ICON,
                if chosen { tk.ink } else { tk.ink_icon },
            ))
            .child(div().flex_1().min_w_0().truncate().child(self.label))
    }
}

/// The name of a group of sections, over its items.
#[derive(IntoElement)]
pub struct NavLabel {
    ui: Ui,
    label: SharedString,
    first: bool,
}

impl NavLabel {
    pub fn new(ui: Ui, label: impl Into<SharedString>) -> Self {
        Self {
            ui,
            label: label.into(),
            first: false,
        }
    }

    /// The first group's name, closer to the search above it.
    pub fn first(mut self, first: bool) -> Self {
        self.first = first;
        self
    }
}

impl RenderOnce for NavLabel {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .px(nav::LABEL_PAD_X)
            .pt(if self.first {
                nav::FIRST_LABEL_PAD_TOP
            } else {
                nav::LABEL_PAD_TOP
            })
            .pb(nav::LABEL_PAD_BOTTOM)
            .text_size(text::CAPTION.size)
            .line_height(text::CAPTION.line_height)
            .font_weight(text::SEMIBOLD)
            .text_color(self.ui.tk.ink_tertiary)
            .child(self.label)
    }
}
