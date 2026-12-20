//! The name of a workspace where it is drawn, as Notion's titles are: a press on it turns it into
//! a field in its place, and the field is drawn here, in a box with a ring in ink while it has the
//! keys. The editor is the popups' own, so a name is typed in one place at a time.

use design_tokens::{Fills, Tokens};
use gpui::{Context, CursorStyle, Div, MouseButton, Stateful, div, prelude::*, px, rgb};

use crate::{
    lively::Palette,
    window::{
        BrowserWindow,
        workspace_name::{NameEdit, NamePlace},
    },
};

/// How high the box of a name is, and its field.
pub(crate) const HEIGHT: f32 = 24.;
/// How far a name's box stands out to each side of its text, which a row that wants its text
/// where it was takes back with a margin as wide.
pub(crate) const INSET: f32 = 6.;
const RADIUS: f32 = 7.;

/// Makes `name` the button that types over the name of the workspace at `index`, at `place`: a
/// faint wash and the text cursor under the pointer say that it can be.
pub(crate) fn pressable(
    name: Stateful<Div>,
    index: usize,
    place: NamePlace,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let fills = Fills::of(palette.dark);
    name.h(px(HEIGHT))
        .flex()
        .items_center()
        .rounded(px(RADIUS))
        .cursor(CursorStyle::IBeam)
        .hover(move |style| style.bg(fills.ghost))
        // What is under a name does not get the press: a row of the list goes to its workspace.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(move |view, _, window, cx| {
            cx.stop_propagation();
            view.begin_workspace_rename(index, place, window, cx)
        }))
}

/// The field the name of the workspace at `index` is typed in, if it is being typed at `place`.
/// It is `width` wide, or, with None, as wide as its row leaves it. The text is the ink's, at the
/// size the place around it has; a place that sets its own text sets it on the box. A press
/// anywhere else keeps what is typed.
pub(crate) fn editor(
    browser: &BrowserWindow,
    index: usize,
    place: NamePlace,
    width: Option<f32>,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Option<Stateful<Div>> {
    if browser.workspace_edit != Some(NameEdit { index, place }) {
        return None;
    }
    let tokens = Tokens::of(palette.dark);
    Some(
        div()
            .id(("workspace-name-field", index))
            .relative()
            .when_some(width, |field, width| field.flex_none().w(px(width)))
            .when(width.is_none(), |field| field.flex_1().min_w_0())
            .h(px(HEIGHT))
            .px(px(INSET))
            .flex()
            .items_center()
            .overflow_hidden()
            .rounded(px(RADIUS))
            .bg(tokens.card)
            .text_color(rgb(palette.ink))
            .cursor(CursorStyle::IBeam)
            // The editor is taller than the box, which cuts it, so that its text is in the middle.
            .child(div().flex_1().min_w_0().child(browser.popup_input.clone()))
            // A ring that takes no room, in ink as a focused field's of the sheets is.
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(RADIUS))
                    .border_1()
                    .border_color(tokens.ink),
            )
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            // A right press in the field is not the list of spaces that a right press on a name
            // makes: the field is being typed in, and the list would take its keys.
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .on_mouse_down_out(
                cx.listener(|view, _, window, cx| view.finish_workspace_rename(true, window, cx)),
            ),
    )
}
