//! A hint under the pointer, as the Mac shows one over a button. The page's native view
//! covers what the window draws, so a hint over the page cuts its own opening in it.

use std::{cell::Cell, rc::Rc};

use engine_cef::OverlayRect;
use gpui::{
    AnyView, App, AppContext as _, Context, IntoElement, Render, SharedString, Window, div,
    prelude::*, px, rgb, rgba,
};

use crate::viewport;

struct Hint {
    text: SharedString,
    opening: Rc<Cell<Option<OverlayRect>>>,
    dark: bool,
}

impl Render for Hint {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // Below the pointer, clear of it.
        div().pt(px(18.)).child(
            div()
                .relative()
                .max_w(px(320.))
                .px(px(6.))
                .py(px(3.))
                .rounded(px(5.))
                .border_1()
                .border_color(rgba(if self.dark { 0xffff_ff24 } else { 0x0000_0029 }))
                .bg(rgb(if self.dark { 0x2c2c2e } else { 0xf6f6f6 }))
                .font_family(".SystemUIFont")
                .text_size(px(11.))
                .line_height(px(14.))
                .text_color(rgb(if self.dark { 0xf5f5f7 } else { 0x1d1d1f }))
                .child(viewport::capture(self.opening.clone(), 5))
                .child(self.text.clone()),
        )
    }
}

/// What `.tooltip` asks for: a hint saying `text`, over the page whose opening is `opening`.
pub(crate) fn hint(
    text: impl Into<SharedString>,
    opening: Rc<Cell<Option<OverlayRect>>>,
    dark: bool,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text = text.into();
    move |_, cx| {
        cx.new(|_| Hint {
            text: text.clone(),
            opening: opening.clone(),
            dark,
        })
        .into()
    }
}
