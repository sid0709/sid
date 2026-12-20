//! Fields: one of a form, which shows what it holds until it is pressed, and the search over the
//! list of sections. A hairline ring that takes no room turns ink while the field has the
//! keyboard.

use design_tokens::{control, nav, radius, text};
use gpui::{AnyElement, App, ClickEvent, ElementId, Pixels, SharedString, Window, div, prelude::*};

use crate::{Press, Ui, button::ring, icon};

/// A field of a form. Until it is pressed it shows what it holds, or what it is for while it is
/// empty; pressed, it holds the editor typed in.
#[derive(IntoElement)]
pub struct Field {
    ui: Ui,
    id: ElementId,
    held: SharedString,
    placeholder: SharedString,
    width: Option<Pixels>,
    typing: Option<(AnyElement, bool)>,
    press: Option<Press>,
}

impl Field {
    pub fn new(ui: Ui, id: impl Into<ElementId>, width: Pixels) -> Self {
        Self {
            ui,
            id: id.into(),
            held: SharedString::default(),
            placeholder: SharedString::default(),
            width: Some(width),
            typing: None,
            press: None,
        }
    }

    /// A field as wide as the room it stands in, for a card whose width is not the field's to say.
    pub fn fluid(ui: Ui, id: impl Into<ElementId>) -> Self {
        Self {
            width: None,
            ..Self::new(ui, id, Pixels::ZERO)
        }
    }

    /// What it holds, and what it says while it holds nothing.
    pub fn holding(
        mut self,
        held: impl Into<SharedString>,
        placeholder: impl Into<SharedString>,
    ) -> Self {
        self.held = held.into();
        self.placeholder = placeholder.into();
        self
    }

    /// The editor typed in, and whether it has the keyboard.
    pub fn typing(mut self, typing: Option<(AnyElement, bool)>) -> Self {
        self.typing = typing;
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

impl RenderOnce for Field {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let tk = self.ui.tk;
        let focused = self.typing.as_ref().is_some_and(|(_, focused)| *focused);
        let field = div()
            .id(self.id)
            .flex_none()
            .relative()
            .when_some(self.width, |field, width| field.w(width))
            .when(self.width.is_none(), |field| field.w_full())
            .h(control::FIELD_HEIGHT)
            .px(control::FIELD_PAD_X)
            .flex()
            .items_center()
            .rounded(radius::FIELD)
            .bg(tk.card)
            .text_size(text::DETAIL.size)
            .line_height(text::DETAIL.line_height)
            .overflow_hidden()
            .cursor_text();
        let field = match self.typing {
            Some((editor, _)) => field.child(div().flex_1().min_w_0().child(editor)),
            None => {
                let empty = self.held.is_empty();
                field
                    .when_some(self.press, |field, press| field.on_click(press))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .when(empty, |shown| shown.text_color(tk.ink_tertiary))
                            .child(if empty { self.placeholder } else { self.held }),
                    )
            }
        };
        field.child(ring(if focused { tk.ink } else { tk.hairline_control }).rounded(radius::FIELD))
    }
}

/// The search over the list of sections: a field with a magnifier before what is typed.
#[derive(IntoElement)]
pub struct SearchField {
    ui: Ui,
    input: AnyElement,
    focused: bool,
}

impl SearchField {
    pub fn new(ui: Ui, input: impl IntoElement, focused: bool) -> Self {
        Self {
            ui,
            input: input.into_any_element(),
            focused,
        }
    }
}

impl RenderOnce for SearchField {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let tk = self.ui.tk;
        div()
            .relative()
            .h(nav::SEARCH_HEIGHT)
            .px(nav::SEARCH_PAD_X)
            .flex()
            .items_center()
            .gap(nav::SEARCH_GAP)
            .rounded(radius::FIELD)
            .bg(tk.card)
            .cursor_text()
            .child(icon("ui/search", control::ICON, tk.ink_tertiary))
            .child(div().flex_1().min_w_0().child(self.input))
            .child(
                ring(if self.focused {
                    tk.ink
                } else {
                    tk.hairline_control
                })
                .rounded(radius::FIELD),
            )
    }
}

/// A field with its name over it and a hint under it, as a sheet's form lays them out.
#[derive(IntoElement)]
pub struct Labeled {
    ui: Ui,
    label: SharedString,
    field: AnyElement,
    hint: Option<SharedString>,
}

impl Labeled {
    pub fn new(ui: Ui, label: impl Into<SharedString>, field: impl IntoElement) -> Self {
        Self {
            ui,
            label: label.into(),
            field: field.into_any_element(),
            hint: None,
        }
    }

    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }
}

impl RenderOnce for Labeled {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let Ui { tk, medium } = self.ui;
        div()
            .flex()
            .flex_col()
            .gap(control::LABEL_GAP)
            .child(
                div()
                    .text_size(text::DETAIL.size)
                    .line_height(text::DETAIL.line_height)
                    .font_weight(medium)
                    .child(self.label),
            )
            .child(div().flex().child(self.field))
            .when_some(self.hint, |labeled, hint| {
                labeled.child(
                    div()
                        .flex()
                        .flex_col()
                        .text_size(text::CAPTION.size)
                        .line_height(text::CAPTION.line_height)
                        .text_color(tk.ink_tertiary)
                        .child(hint),
                )
            })
    }
}

/// A form of its own inside a sheet: its title, what it says, its fields and its button.
#[derive(IntoElement)]
pub struct Block {
    ui: Ui,
    title: SharedString,
    notes: Vec<SharedString>,
    fields: Vec<AnyElement>,
    action: Option<AnyElement>,
}

impl Block {
    pub fn new(ui: Ui, title: impl Into<SharedString>) -> Self {
        Self {
            ui,
            title: title.into(),
            notes: Vec::new(),
            fields: Vec::new(),
            action: None,
        }
    }

    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.notes.push(note.into());
        self
    }

    pub fn field(mut self, field: impl IntoElement) -> Self {
        self.fields.push(field.into_any_element());
        self
    }

    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.action = Some(action.into_any_element());
        self
    }
}

impl RenderOnce for Block {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let tk = self.ui.tk;
        div()
            .flex()
            .flex_col()
            .gap(design_tokens::sheet::BLOCK_GAP)
            .child(
                div()
                    .text_size(text::BODY.size)
                    .line_height(text::BODY.line_height)
                    .font_weight(text::SEMIBOLD)
                    .child(self.title),
            )
            .children(self.notes.into_iter().map(move |note| {
                div()
                    .flex()
                    .flex_col()
                    .text_size(text::CAPTION.size)
                    .line_height(text::CAPTION.line_height)
                    .text_color(tk.ink_secondary)
                    .child(note)
            }))
            .children(
                self.fields
                    .into_iter()
                    .map(|field| div().flex().child(field)),
            )
            .when_some(self.action, |block, action| {
                block.child(div().flex().justify_end().child(action))
            })
    }
}
