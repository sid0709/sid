//! The small forms the browser's popups ask a line or two of text in (a name, an address): a
//! title, each line with its name over it, and the buttons that settle it. They are laid out as a
//! sheet's forms are (`design_ui`'s `Labeled`, `Field` and `Button`), in a card the size of a
//! menu, with the measures of `design_tokens::form`.

use design_tokens::{Tokens, form as measure, text};
use design_ui::{Button, Field, Labeled, Ui};
use gpui::{Context, Div, Entity, Focusable as _, FontWeight, Window, div, prelude::*};

use crate::{address_bar::AddressBar, lively::Palette, locale::t, window::BrowserWindow};

/// What a form is called, and the word on the button that settles it.
#[derive(Clone, Copy)]
pub(super) struct Form {
    pub(super) title: &'static str,
    pub(super) action: &'static str,
}

impl Form {
    pub(super) const fn new(title: &'static str, action: &'static str) -> Self {
        Self { title, action }
    }
}

/// One line of a form: what it is, and the editor it is typed in.
pub(super) struct Line<'a> {
    pub(super) label: &'static str,
    pub(super) editor: &'a Entity<AddressBar>,
    /// The form cannot be settled while this line is empty.
    pub(super) required: bool,
}

impl<'a> Line<'a> {
    pub(super) fn required(label: &'static str, editor: &'a Entity<AddressBar>) -> Self {
        Self {
            label,
            editor,
            required: true,
        }
    }

    pub(super) fn optional(label: &'static str, editor: &'a Entity<AddressBar>) -> Self {
        Self {
            label,
            editor,
            required: false,
        }
    }
}

/// Whether every line a form needs has something in it: `lines` gives, for each one, whether it
/// is required and whether it is empty.
fn settled(lines: impl IntoIterator<Item = (bool, bool)>) -> bool {
    lines
        .into_iter()
        .all(|(required, empty)| !required || !empty)
}

/// Whether the form can be settled now.
fn ready(lines: &[Line<'_>], cx: &Context<BrowserWindow>) -> bool {
    settled(
        lines
            .iter()
            .map(|line| (line.required, line.editor.read(cx).text().trim().is_empty())),
    )
}

/// The card of a form. `window` is the one the card is drawn in, if the caller has it: it says
/// which line has the keyboard; without it the line the person is typing in is taken to have it.
pub(super) fn form(
    form: Form,
    lines: &[Line<'_>],
    window: Option<&Window>,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let tokens = Tokens::of(palette.dark);
    let ui = Ui::new(tokens, text::FAMILY);
    let ready = ready(lines, cx);
    let fields = lines.iter().enumerate().map(|(index, line)| {
        let focused =
            window.is_none_or(|window| line.editor.read(cx).focus_handle(cx).is_focused(window));
        Labeled::new(
            ui,
            t(line.label),
            Field::fluid(ui, ("popup-field", index))
                .typing(Some((line.editor.clone().into_any_element(), focused))),
        )
    });
    div()
        .flex()
        .flex_col()
        .gap(measure::GAP)
        .px(measure::PAD)
        .pt(measure::HEAD_TOP)
        .pb(measure::PAD)
        .text_color(tokens.ink)
        .child(
            // Level with the button that closes the card, which is at its top right.
            div()
                .h(measure::HEAD_HEIGHT)
                .flex()
                .items_center()
                .pr(measure::HEAD_END - measure::PAD)
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(text::BODY.size)
                        .line_height(text::BODY.line_height)
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(t(form.title)),
                ),
        )
        .children(fields)
        .child(
            div()
                .flex()
                .justify_end()
                .gap(measure::ACTIONS_GAP)
                .child(
                    Button::new(ui, "cancel-popup", t("Cancel"))
                        .on_click(cx.listener(|view, _, window, cx| view.close_popup(window, cx))),
                )
                .child(
                    Button::new(ui, "submit-popup", t(form.action))
                        .primary()
                        .disabled(!ready)
                        .on_click(cx.listener(|view, _, window, cx| view.submit_popup(window, cx))),
                ),
        )
}

/// The form that asks the one line most of them do, `label` over the popup's own editor: a name
/// or an address the person must give.
pub(super) fn input(
    browser: &BrowserWindow,
    form_of: Form,
    label: &'static str,
    window: Option<&Window>,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    form(
        form_of,
        &[Line::required(label, &browser.popup_input)],
        window,
        palette,
        cx,
    )
}

/// The form that names a window, which a name may be taken off of: it can be settled empty.
pub(super) fn window_name(
    browser: &BrowserWindow,
    window: Option<&Window>,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    form(
        Form::new("Name Window", "Save"),
        &[Line::optional("Name", &browser.popup_input)],
        window,
        palette,
        cx,
    )
}

/// The form of a bookmark: its name, which falls back to the address, and the address.
pub(super) fn bookmark(
    browser: &BrowserWindow,
    title: &'static str,
    window: Option<&Window>,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    form(
        Form::new(title, "Save"),
        &[
            Line::optional("Name", &browser.popup_input),
            Line::required("Address", &browser.bookmark_url),
        ],
        window,
        palette,
        cx,
    )
}

/// Every word the forms of `popup.rs` and the ones above draw, for the test that they have Korean:
/// keep it in step with them.
#[cfg(test)]
const WORDS: &[&str] = &[
    // Titles.
    "Bookmark All Tabs",
    "Name Window",
    "New Bookmark",
    "Edit Bookmark",
    "Rename Bookmark",
    "New Bookmark Folder",
    "New Workspace",
    "Rename Workspace",
    "Tab Group",
    "Pin a Favorite",
    "Add a Shortcut",
    // Lines.
    "Name",
    "Address",
    "Folder name",
    // Buttons.
    "Cancel",
    "Create",
    "Save",
    "Add",
    "Pin",
];

#[cfg(test)]
mod tests {
    use design_tokens::form as measure;

    use super::{WORDS, settled};
    use crate::locale::{t, testing::drawn_in};

    #[test]
    fn a_form_waits_for_the_lines_it_needs_and_not_for_the_others() {
        // A name wanted, and given; or not wanted, and not given.
        assert!(settled([(true, false)]));
        assert!(settled([(false, true)]));
        // A name wanted and not given.
        assert!(!settled([(true, true)]));
        // The name a bookmark may go without, with its address given or not.
        assert!(settled([(false, true), (true, false)]));
        assert!(!settled([(false, true), (true, true)]));
        assert!(settled([]));
    }

    #[test]
    fn every_word_of_the_forms_has_its_korean() {
        let (_, missing) = drawn_in(true, || {
            for word in WORDS {
                t(word);
            }
        });
        assert!(missing.is_empty(), "no Korean for {missing:?}");
    }

    #[test]
    fn the_title_stops_where_the_close_button_of_the_card_starts() {
        // The button is 28 across and 8 in from the card's end; the title's row has the card's
        // padding at its end already.
        assert_eq!(f32::from(measure::HEAD_END), 8. + 28.);
        assert!(measure::HEAD_END > measure::PAD);
        // The title's row is as high as the button and starts where it does, so they are level.
        assert_eq!(f32::from(measure::HEAD_HEIGHT), 28.);
        assert_eq!(f32::from(measure::HEAD_TOP), 8.);
    }
}
