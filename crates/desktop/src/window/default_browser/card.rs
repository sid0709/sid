//! How the card that offers to make Sid the default browser looks: a floating card in the page's
//! bottom right corner, drawn with the design system's parts (`design_tokens::prompt`,
//! `design_ui::Button`). Sid's mark on a tile, what it asks and why, a quiet way to say never, the
//! button, and a cross to pass it over for now.

use design_tokens::{Tokens, brand, prompt, shadow, text};
use design_ui::{Button, Press, Ui};
use gpui::{AnyElement, Div, FontWeight, Stateful, div, prelude::*, px};

use crate::{
    chrome::popup::look::{close_button, page_edge},
    lively::Palette,
    locale::t,
};

#[cfg(test)]
mod tests;

/// Whether Sid offers itself: it knows it is not the default browser, the person has not said never
/// to ask, and has not passed the card over since Sid started.
pub(super) fn offered(status: Option<bool>, never: bool, passed_over: bool) -> bool {
    status == Some(false) && !never && !passed_over
}

/// What a press on each of the card's three parts does.
pub(super) struct Presses {
    pub never: Press,
    pub make: Press,
    pub close: Press,
}

/// The card, `cut` being what opens the page beneath it (`ViewportState::capture_card`).
pub(super) fn card(palette: Palette, cut: AnyElement, presses: Presses) -> Stateful<Div> {
    let tk = Tokens::of(palette.dark);
    let ui = Ui::new(tk, text::FAMILY);
    let medium = text::medium(text::FAMILY);
    let words = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .gap(prompt::TEXT_GAP)
        .child(
            div()
                .pr(px(24.))
                .text_size(text::BODY.size)
                .line_height(text::BODY.line_height)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(tk.ink)
                .child(t("Make Sid your default browser"))
                .debug_selector(|| "default-browser-title".into()),
        )
        .child(
            div()
                .text_size(text::DETAIL.size)
                .line_height(text::DETAIL.line_height)
                .text_color(tk.ink_tertiary)
                .child(t("Links from other apps will open here, ready for Sid to work on."))
                .debug_selector(|| "default-browser-why".into()),
        );
    let head = div()
        .flex()
        .items_start()
        .gap(prompt::GAP)
        .child(
            div()
                .flex_none()
                .size(prompt::TILE)
                .flex()
                .items_center()
                .justify_center()
                .rounded(prompt::TILE_RADIUS)
                .bg(brand::wash(palette.dark))
                .child(design_ui::agent_mark(prompt::MARK))
                .debug_selector(|| "default-browser-tile".into()),
        )
        .child(words);
    let actions = div()
        .mt(prompt::ACTIONS_TOP)
        .pl(prompt::TILE + prompt::GAP)
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .id("dismiss-default-browser")
                .text_size(text::DETAIL.size)
                .line_height(text::DETAIL.line_height)
                .font_weight(medium)
                .text_color(tk.ink_tertiary)
                .underline()
                .cursor_pointer()
                .hover(move |style| style.text_color(tk.ink))
                .child(t("Don’t ask again"))
                .debug_selector(|| "default-browser-never".into())
                .on_click(presses.never),
        )
        .child(
            div()
                .flex_none()
                .child(
                    Button::new(ui, "make-default-browser", t("Make Default"))
                        .brand()
                        .on_click(presses.make),
                )
                .debug_selector(|| "default-browser-make".into()),
        );
    let close = div()
        .absolute()
        .top(prompt::CLOSE_INSET)
        .right(prompt::CLOSE_INSET)
        .child(close_button(palette).on_click(presses.close))
        .debug_selector(|| "default-browser-close".into());
    div()
        .id("default-browser-card")
        .absolute()
        .right(prompt::MARGIN)
        .bottom(prompt::MARGIN)
        .w(prompt::WIDTH)
        .occlude()
        // These shadows are seen where Sid draws what is under the card (a start page, Settings).
        // Over a page they are drawn again: by the engine on a Mac (`engine-cef`,
        // `host/macos/card.rs`), and on Windows by the window (`window/shade.rs`).
        .child(
            div()
                .absolute()
                .inset_0()
                .rounded(px(prompt::RADIUS))
                .shadow(shadow(tk.shadow_pop)),
        )
        .child(
            div()
                .relative()
                .flex()
                .flex_col()
                .p(prompt::PAD)
                .rounded(px(prompt::RADIUS))
                .bg(tk.card)
                .child(cut)
                .child(head)
                .child(actions)
                .child(close)
                .child(page_edge(prompt::RADIUS, palette))
                .debug_selector(|| "default-browser-card".into()),
        )
}
