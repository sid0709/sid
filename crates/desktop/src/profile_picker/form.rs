//! Removing a profile, as the canvas asks it: a dialog over the picker with the profile's mark,
//! "Remove “Name” from the picker?", what that means, Cancel and the red Remove from picker.

use gpui::{Context, FontWeight, Stateful, div, prelude::*, px};

use super::{
    PickerMode, ProfilePicker, error_message,
    look::Look,
    parts::{IN_DIALOG, Kind, button, colour_index, mark},
};
use crate::app;

impl ProfilePicker {
    pub(super) fn remove_dialog(
        &self,
        id: u64,
        look: Look,
        cx: &Context<Self>,
    ) -> Stateful<gpui::Div> {
        let name = app::directory(cx)
            .get(id)
            .map_or_else(String::new, |profile| profile.name.clone());
        let dialog = div()
            .w(px(400.))
            .p(px(24.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .rounded(px(22.))
            .bg(look.card)
            .shadow(look.sheet_shadow())
            .child(
                mark(look, IN_DIALOG, Some(id), colour_index(id, cx), &name, cx).mb(px(4.)),
            )
            .child(
                div()
                    .text_size(px(18.))
                    .line_height(px(24.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(format!("Remove “{name}” from the picker?")),
            )
            .child(
                div()
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .text_color(look.tk.ink_secondary)
                    .child("The profile will disappear from the picker and the profile menu. Its saved data will stay on disk."),
            )
            .when_some(self.error.clone(), |dialog, error| {
                dialog.child(error_message(error, look))
            })
            .child(
                div()
                    .mt(px(10.))
                    .flex()
                    .justify_end()
                    .gap(px(8.))
                    .child(
                        button("cancel-profile", None, "Cancel", Kind::Plain, 40., true, look)
                            .on_click(cx.listener(|picker, _, window, cx| {
                                picker.show(PickerMode::List, window, cx)
                            })),
                    )
                    .child(
                        button(
                            "confirm-profile",
                            None,
                            "Remove from picker",
                            Kind::Danger,
                            40.,
                            true,
                            look,
                        )
                        .on_click(cx.listener(|picker, _, window, cx| picker.submit(window, cx))),
                    ),
            );
        scrim("profile-remove", look).child(dialog)
    }
}

/// What lies over the picker under a sheet or a dialog, which keeps the cards from the pointer.
pub(super) fn scrim(id: &'static str, look: Look) -> Stateful<gpui::Div> {
    div()
        .id(id)
        .absolute()
        .inset_0()
        .occlude()
        .flex()
        .items_center()
        .justify_center()
        .px(px(16.))
        .bg(look.scrim)
}
