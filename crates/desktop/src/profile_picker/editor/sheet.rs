//! The sheet that makes or edits a profile, as the canvas draws it: the profile's mark with "New
//! profile" or "Edit profile", its name, its colour, a card with Block ads and trackers and Use a
//! proxy (the proxy's kind, where it is, its login, a paste of all four, and Check, which says the
//! address pages go out from), and at its foot Remove from picker…, Cancel and Create or Save.

use gpui::{
    Context, Div, Entity, Focusable as _, FontWeight, Stateful, Window, div, prelude::*, px, rgb,
};

use crate::{address_bar::AddressBar, app, chrome::popup::toolbar::PROFILE_COLORS};

use super::super::{
    form::scrim,
    look::{Look, ring},
    parts::{self, IN_SHEET, Kind, button, label, mark},
};
use super::{PickerMode, ProfilePicker, error_message};

const COLOR_NAMES: [&str; 6] = ["Blue", "Pink", "Sky", "Purple", "Teal", "Orange"];

impl ProfilePicker {
    /// The sheet over the picker.
    pub(in crate::profile_picker) fn editor_sheet(
        &self,
        window: &Window,
        look: Look,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let height = window.viewport_size().height.to_f64() as f32;
        let existing = match self.mode {
            PickerMode::Rename(id) => Some(id),
            _ => None,
        };
        let colour = self
            .color
            .map_or_else(|| existing.map_or(0, |id| id as usize), usize::from)
            % PROFILE_COLORS.len();
        let name = self.input.read(cx).text().to_owned();
        let signed_in = existing
            .and_then(|id| app::directory(cx).get(id))
            .is_some_and(|profile| profile.picture.is_some());
        let sub = match existing {
            None => "It opens in its own window when you create it.",
            Some(_) if signed_in => "Signed in",
            Some(_) => "Not signed in",
        };
        let note = match existing {
            None => {
                "A new profile starts empty: signed out of every site, with no history, bookmarks or memory vault. A vault can be copied in from another profile in Settings."
            }
            Some(0) => "The Default profile is the one the agent works in. It cannot be removed.",
            Some(_) => "Removing a profile takes it off the picker. Its saved data stays on disk.",
        };
        let header = div()
            .flex_none()
            .pt(px(22.))
            .px(px(24.))
            .pb(px(16.))
            .flex()
            .items_center()
            .gap(px(14.))
            .child(mark(look, IN_SHEET, existing, colour, &name, cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .text_size(px(20.))
                            .line_height(px(26.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(if existing.is_none() {
                                "New profile"
                            } else {
                                "Edit profile"
                            }),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(13.))
                            .line_height(px(18.))
                            .text_color(look.tk.ink_secondary)
                            .child(sub),
                    ),
            );
        let body = div()
            .pt(px(4.))
            .px(px(24.))
            .pb(px(20.))
            .flex()
            .flex_col()
            .gap(px(18.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(label("Name"))
                    .child(input_field("profile-name", &self.input, window, look, cx)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(label("Colour"))
                    .child(self.colours(colour, look, cx)),
            )
            .child(self.options_card(window, look, cx))
            .child(
                div()
                    .text_size(px(13.))
                    .line_height(px(18.))
                    .text_color(look.tk.ink_secondary)
                    .child(note),
            )
            .when_some(self.error.clone(), |body, error| {
                body.child(error_message(error, look))
            });
        let can_save = self.can_save(cx);
        let footer = div()
            .flex_none()
            .pt(px(14.))
            .px(px(24.))
            .pb(px(18.))
            .flex()
            .items_center()
            .gap(px(8.))
            .border_t_1()
            .border_color(look.line)
            .when_some(existing.filter(|id| *id != 0), |footer, id| {
                footer.child(
                    button(
                        "remove-from-picker",
                        None,
                        "Remove from picker…",
                        Kind::DangerText,
                        38.,
                        true,
                        look,
                    )
                    .ml(px(-10.))
                    .px(px(12.))
                    .on_click(cx.listener(move |picker, _, window, cx| {
                        picker.show(PickerMode::Remove(id), window, cx);
                    })),
                )
            })
            .child(div().flex_1())
            .child(
                button(
                    "cancel-profile",
                    None,
                    "Cancel",
                    Kind::Plain,
                    40.,
                    true,
                    look,
                )
                .px(px(16.))
                .on_click(
                    cx.listener(|picker, _, window, cx| picker.show(PickerMode::List, window, cx)),
                ),
            )
            .child(
                button(
                    "confirm-profile",
                    None,
                    if existing.is_none() { "Create" } else { "Save" },
                    Kind::Primary,
                    40.,
                    can_save,
                    look,
                )
                .when(can_save, |button| {
                    button.on_click(
                        cx.listener(|picker, _, window, cx| picker.save_editor(window, cx)),
                    )
                }),
            );
        let sheet = div()
            .w(px(520.))
            .max_h(px((height - 40.).min(636.)))
            .flex()
            .flex_col()
            .overflow_hidden()
            .rounded(px(22.))
            .bg(look.card)
            .shadow(look.sheet_shadow())
            .child(header)
            .child(
                div()
                    .id("profile-editor-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(body),
            )
            .child(footer);
        scrim("profile-editor", look).child(sheet)
    }

    /// The six colours: discs 28 across in round places 40 across; the chosen one with a white ring
    /// and a blue one round it.
    fn colours(&self, selected: usize, look: Look, cx: &Context<Self>) -> Div {
        div()
            .flex()
            .gap(px(4.))
            .ml(px(-6.))
            .children(
                PROFILE_COLORS
                    .into_iter()
                    .enumerate()
                    .map(|(index, color)| {
                        let disc = div().size(px(28.)).rounded_full().bg(rgb(color));
                        let disc = if index == selected {
                            disc.shadow(vec![ring(look.card, 2.), ring(look.accent, 4.)])
                        } else {
                            disc.border_1().border_color(gpui::Rgba {
                                a: 0.08,
                                ..rgb(0x000000)
                            })
                        };
                        div()
                            .id(("profile-color", index))
                            .size(px(40.))
                            .rounded_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .child(disc)
                            .tooltip(crate::hint::hint(
                                COLOR_NAMES[index],
                                Default::default(),
                                look.dark,
                            ))
                            .on_click(cx.listener(move |picker, _, _, cx| {
                                picker.color = Some(index as u8);
                                cx.notify();
                            }))
                    }),
            )
    }

    /// The card of the profile's options: the blocker, and the proxy with its form while it is on.
    fn options_card(&self, window: &Window, look: Look, cx: &Context<Self>) -> Div {
        let editor = &self.editor;
        let card = div()
            .flex()
            .flex_col()
            .rounded(px(14.))
            .shadow(vec![ring(look.ring, 1.)])
            .child(
                switch_row(
                    "profile-blocks",
                    "Block ads and trackers",
                    "In this profile’s tabs, with the blocker set up in Settings.",
                    editor.blocks_ads,
                    look,
                )
                .on_click(cx.listener(|picker, _, _, cx| {
                    picker.editor.blocks_ads = !picker.editor.blocks_ads;
                    cx.notify();
                })),
            )
            .child(div().h(px(1.)).mx(px(16.)).bg(look.line))
            .child(
                switch_row(
                    "profile-proxy",
                    "Use a proxy",
                    "This profile’s pages go out from the proxy’s address, never from this Mac’s.",
                    editor.uses_proxy,
                    look,
                )
                .on_click(cx.listener(|picker, _, _, cx| {
                    picker.editor.uses_proxy = !picker.editor.uses_proxy;
                    cx.notify();
                })),
            );
        if !editor.uses_proxy {
            return card;
        }
        card.child(self.proxy_form(window, look, cx))
    }
}

/// A field of the sheet round an input; a press anywhere in it types there.
pub(super) fn input_field(
    id: &'static str,
    input: &Entity<AddressBar>,
    window: &Window,
    look: Look,
    cx: &gpui::App,
) -> Stateful<Div> {
    let focus = input.read(cx).focus_handle(cx);
    parts::field(focus.is_focused(window), look)
        .id(id)
        .child(div().flex_1().min_w_0().child(input.clone()))
        .on_click(move |_, window, _| window.focus(&focus))
}

/// A row of the options card: its title and what it means, and the switch at its end. The whole row
/// is the switch.
fn switch_row(
    id: &'static str,
    title: &'static str,
    detail: &'static str,
    on: bool,
    look: Look,
) -> Stateful<Div> {
    let wash = look.grey;
    div()
        .id(id)
        .py(px(14.))
        .px(px(16.))
        .flex()
        .items_center()
        .gap(px(14.))
        .rounded(px(14.))
        .cursor_pointer()
        .hover(move |style| style.bg(wash))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                .child(
                    div()
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .text_color(look.tk.ink_secondary)
                        .child(detail),
                ),
        )
        .child(parts::switch((id, 0usize), on, look))
}
