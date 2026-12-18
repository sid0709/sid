//! A page that scrolls, a section's head, a group of rows under its own heading, and the notice
//! of what a change did: the canvas's `max-width: 820px; padding: 28px 40px 64px` column.

use design_tokens::{group, notice, page, radius, text};
use gpui::{
    AnyElement, App, Div, ElementId, ScrollHandle, SharedString, Stateful, Window, div, prelude::*,
};

use crate::Ui;

/// A page that scrolls: its sections in a column at most `page::MAX_WIDTH` wide, in from the
/// window's edges, filling the room beside the list of sections.
///
/// The scroller is a flex column, not GPUI's default block. A block that holds a column with a
/// maximum width has GPUI's layout (taffy) measure that column against a min-content width, where
/// each text is one long line, and its cache hands that size back for the real width, because
/// the maximum makes both come out the same: each card is then a line shorter than the words it
/// wraps, and cuts them.
#[derive(IntoElement)]
pub struct Page {
    id: ElementId,
    scroll: Option<ScrollHandle>,
    children: Vec<AnyElement>,
}

impl Page {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            scroll: None,
            children: Vec::new(),
        }
    }

    /// Where the page is scrolled to, kept by `handle`, which can also move it.
    pub fn scroll(mut self, handle: &ScrollHandle) -> Self {
        self.scroll = Some(handle.clone());
        self
    }
}

impl ParentElement for Page {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Page {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .id(self.id)
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scroll()
            .when_some(self.scroll, |page_, handle| page_.track_scroll(&handle))
            .flex()
            .flex_col()
            .child(
                div()
                    .flex_none()
                    .max_w(page::MAX_WIDTH)
                    .pt(page::PAD_TOP)
                    .px(page::PAD_X)
                    .pb(page::PAD_BOTTOM)
                    .flex()
                    .flex_col()
                    .gap(page::GAP)
                    .children(self.children),
            )
    }
}

/// A section's title, and the line under it that says what the section is for.
#[derive(IntoElement)]
pub struct SectionHead {
    ui: Ui,
    title: SharedString,
    line: Option<SharedString>,
}

impl SectionHead {
    pub fn new(ui: Ui, title: impl Into<SharedString>) -> Self {
        Self {
            ui,
            title: title.into(),
            line: None,
        }
    }

    pub fn line(mut self, line: impl Into<SharedString>) -> Self {
        let line = line.into();
        self.line = (!line.is_empty()).then_some(line);
        self
    }
}

impl RenderOnce for SectionHead {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(page::HEAD_GAP)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .text_size(text::TITLE.size)
                    .line_height(text::TITLE.line_height)
                    .font_weight(text::SEMIBOLD)
                    .child(self.title),
            )
            .when_some(self.line, |head, line| {
                head.child(
                    div()
                        .flex()
                        .flex_col()
                        .text_size(text::BODY.size)
                        .line_height(text::BODY.line_height)
                        .text_color(self.ui.tk.ink_secondary)
                        .child(line),
                )
            })
    }
}

/// A group of rows in a section: its heading, the line under it, and its card.
#[derive(IntoElement)]
pub struct Group {
    ui: Ui,
    title: SharedString,
    line: Option<SharedString>,
    card: AnyElement,
    handle: Option<(ElementId, Handle)>,
}

/// What a group's head is made into, given an id of its own.
type Handle = Box<dyn FnOnce(Stateful<Div>) -> Stateful<Div>>;

impl Group {
    pub fn new(ui: Ui, title: impl Into<SharedString>, card: impl IntoElement) -> Self {
        Self {
            ui,
            title: title.into(),
            line: None,
            card: card.into_any_element(),
            handle: None,
        }
    }

    /// The head is something to hold the group by, such as to drag it to another place: what
    /// `make` makes of it, given the id `id`.
    pub fn handle(
        mut self,
        id: impl Into<ElementId>,
        make: impl FnOnce(Stateful<Div>) -> Stateful<Div> + 'static,
    ) -> Self {
        self.handle = Some((id.into(), Box::new(make)));
        self
    }

    pub fn line(mut self, line: impl Into<SharedString>) -> Self {
        let line = line.into();
        self.line = (!line.is_empty()).then_some(line);
        self
    }
}

impl RenderOnce for Group {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let head = div()
            .px(group::INSET)
            .flex()
            .flex_col()
            .gap(group::HEAD_GAP)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .text_size(text::LEAD.size)
                    .line_height(text::LEAD.line_height)
                    .font_weight(text::SEMIBOLD)
                    .child(self.title),
            )
            .when_some(self.line, |head, line| {
                head.child(
                    div()
                        .flex()
                        .flex_col()
                        .text_size(text::DETAIL.size)
                        .line_height(text::DETAIL.line_height)
                        .text_color(self.ui.tk.ink_secondary)
                        .child(line),
                )
            });
        let head = match self.handle {
            Some((id, make)) => make(head.id(id)).into_any_element(),
            None => head.into_any_element(),
        };
        div()
            .flex()
            .flex_col()
            .gap(group::GAP)
            .mt(group::TOP)
            .child(head)
            .child(self.card)
    }
}

/// What the last change said, over the page: on a tile, or on a red wash when it was refused.
#[derive(IntoElement)]
pub struct Notice {
    ui: Ui,
    said: SharedString,
    error: bool,
}

impl Notice {
    pub fn new(ui: Ui, said: impl Into<SharedString>, error: bool) -> Self {
        Self {
            ui,
            said: said.into(),
            error,
        }
    }
}

impl RenderOnce for Notice {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let tk = self.ui.tk;
        div()
            .flex()
            .flex_col()
            .px(notice::PAD_X)
            .py(notice::PAD_Y)
            .rounded(radius::FIELD)
            .bg(if self.error { tk.error_wash } else { tk.tile })
            .text_color(if self.error { tk.error } else { tk.ink })
            .text_size(text::DETAIL.size)
            .line_height(text::DETAIL.line_height)
            .child(self.said)
    }
}
